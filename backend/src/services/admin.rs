//! Админ-панель MERCANT: статистика, настройки канала, поиск/модерация игроков, выдача CR и предметов.
//! Доступ строго по числовому telegram_id из подписанной X-Init-Data (auth::admin_from_header).

use crate::auth;
use crate::errors::AppError;
use crate::services::balances::{credit_balance, debit_balance, CreditRequest, DebitRequest};
use crate::services::items::create_item_instance;
use crate::services::notifications::create_notification;
use crate::services::promos::{get_channel_info, ChannelInfo};
use crate::AppState;
use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::Json;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use tracing::info;
use uuid::Uuid;

#[derive(Debug, Serialize)]
pub struct AdminStats {
    pub users_total: i64,
    pub users_active_24h: i64,
    pub total_cr: i64,
    pub items_instances_total: i64,
    pub active_listings: i64,
    pub open_bug_reports: i64,
    pub active_promos: i64,
    pub active_giveaways: i64,
    pub channel_id: String,
    pub channel_link: String,
}

/// GET /channel — публичная информация о Telegram-канале проекта (если настроен).
pub async fn public_channel_handler(
    State(state): State<AppState>,
) -> Result<Json<ChannelInfo>, AppError> {
    Ok(Json(get_channel_info(&state).await?))
}

/// GET /admin/stats — общая статистика проекта и текущие настройки канала.
pub async fn stats_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<AdminStats>, AppError> {
    auth::admin_from_header(&state, &headers).await?;

    let users_total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE is_bot = false")
        .fetch_one(&state.db)
        .await
        .map_err(AppError::Database)?;

    let users_active_24h: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM users WHERE is_bot = false AND last_seen_at IS NOT NULL AND last_seen_at > now() - INTERVAL '24 hours'",
    )
    .fetch_one(&state.db)
    .await
    .map_err(AppError::Database)?;

    let total_cr: i64 = sqlx::query_scalar(
        "SELECT LEAST(COALESCE(SUM(b.cr), 0), 9223372036854775807)::BIGINT \
         FROM balances b JOIN users u ON u.id = b.user_id WHERE u.is_bot = false",
    )
        .fetch_one(&state.db)
        .await
        .map_err(AppError::Database)?;

    let items_instances_total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM item_instances")
        .fetch_one(&state.db)
        .await
        .map_err(AppError::Database)?;

    let active_listings: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM marketplace_listings WHERE status = 'active'",
    )
    .fetch_one(&state.db)
    .await
    .map_err(AppError::Database)?;

    let open_bug_reports: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM bug_reports WHERE status IN ('new', 'approved')",
    )
    .fetch_one(&state.db)
    .await
    .map_err(AppError::Database)?;

    let active_promos: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM promo_codes WHERE is_active = true AND (expires_at IS NULL OR expires_at > now())",
    )
    .fetch_one(&state.db)
    .await
    .map_err(AppError::Database)?;

    let active_giveaways: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM giveaways WHERE status = 'active' AND ends_at > now()",
    )
    .fetch_one(&state.db)
    .await
    .map_err(AppError::Database)?;

    let channel = get_channel_info(&state).await?;

    Ok(Json(AdminStats {
        users_total,
        users_active_24h,
        total_cr,
        items_instances_total,
        active_listings,
        open_bug_reports,
        active_promos,
        active_giveaways,
        channel_id: channel.channel_id,
        channel_link: channel.channel_link,
    }))
}

#[derive(Debug, Deserialize)]
pub struct UpdateChannelRequest {
    pub channel_id: String,
    #[serde(default)]
    pub channel_link: String,
}

/// POST /admin/settings/channel — задать Telegram-канал (@username или -100...) для проверки подписки.
pub async fn update_channel_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<UpdateChannelRequest>,
) -> Result<Json<ChannelInfo>, AppError> {
    let (_, tg_id) = auth::admin_from_header(&state, &headers).await?;

    let cid = req.channel_id.trim().to_string();
    let mut link = req.channel_link.trim().to_string();
    if link.is_empty() && cid.starts_with('@') {
        link = format!("https://t.me/{}", cid.trim_start_matches('@'));
    }

    for (k, v) in [("promo_channel", &cid), ("promo_channel_link", &link)] {
        sqlx::query(
            "INSERT INTO app_settings (key, value, updated_at) VALUES ($1, $2, now()) \
             ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value, updated_at = now()",
        )
        .bind(k)
        .bind(v)
        .execute(&state.db)
        .await
        .map_err(AppError::Database)?;
    }

    info!("админ {} обновил канал промокодов: '{}' ({})", tg_id, cid, link);
    Ok(Json(ChannelInfo {
        channel_id: cid,
        channel_link: link,
    }))
}

#[derive(Debug, Deserialize)]
pub struct UsersQuery {
    #[serde(default)]
    pub q: String,
}

#[derive(Debug, Serialize, FromRow)]
pub struct AdminUserRow {
    pub id: Uuid,
    pub telegram_id: i64,
    pub username: Option<String>,
    pub first_name: Option<String>,
    pub cr: i64,
    pub level: i32,
    pub is_premium: bool,
    pub is_banned: bool,
    pub ban_reason: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// GET /admin/users?q=... — поиск игроков по username / числовому telegram_id или список последних.
pub async fn list_users_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<UsersQuery>,
) -> Result<Json<Vec<AdminUserRow>>, AppError> {
    auth::admin_from_header(&state, &headers).await?;
    let q = query.q.trim().trim_start_matches('@').to_string();

    let rows: Vec<AdminUserRow> = if q.is_empty() {
        sqlx::query_as(
            "SELECT u.id, u.telegram_id, u.username, u.first_name, COALESCE(b.cr, 0) AS cr, \
                    (1 + COALESCE(p.xp, 0) / $1)::INTEGER AS level, \
                    (p.premium_until IS NOT NULL AND p.premium_until > now()) AS is_premium, \
                    u.is_banned, u.ban_reason, u.created_at::timestamptz AS created_at \
             FROM users u \
             LEFT JOIN balances b ON b.user_id = u.id \
             LEFT JOIN user_profiles p ON p.user_id = u.id \
             WHERE u.is_bot = false \
             ORDER BY u.created_at DESC LIMIT 30",
        )
        .bind(crate::services::profile::XP_PER_LEVEL)
        .fetch_all(&state.db)
        .await
        .map_err(AppError::Database)?
    } else if let Ok(tg_num) = q.parse::<i64>() {
        sqlx::query_as(
            "SELECT u.id, u.telegram_id, u.username, u.first_name, COALESCE(b.cr, 0) AS cr, \
                    (1 + COALESCE(p.xp, 0) / $1)::INTEGER AS level, \
                    (p.premium_until IS NOT NULL AND p.premium_until > now()) AS is_premium, \
                    u.is_banned, u.ban_reason, u.created_at::timestamptz AS created_at \
             FROM users u \
             LEFT JOIN balances b ON b.user_id = u.id \
             LEFT JOIN user_profiles p ON p.user_id = u.id \
             WHERE u.telegram_id = $2 \
             ORDER BY u.created_at DESC LIMIT 30",
        )
        .bind(crate::services::profile::XP_PER_LEVEL)
        .bind(tg_num)
        .fetch_all(&state.db)
        .await
        .map_err(AppError::Database)?
    } else {
        let pattern = format!("%{}%", q);
        sqlx::query_as(
            "SELECT u.id, u.telegram_id, u.username, u.first_name, COALESCE(b.cr, 0) AS cr, \
                    (1 + COALESCE(p.xp, 0) / $1)::INTEGER AS level, \
                    (p.premium_until IS NOT NULL AND p.premium_until > now()) AS is_premium, \
                    u.is_banned, u.ban_reason, u.created_at::timestamptz AS created_at \
             FROM users u \
             LEFT JOIN balances b ON b.user_id = u.id \
             LEFT JOIN user_profiles p ON p.user_id = u.id \
             WHERE u.is_bot = false AND (u.username ILIKE $2 OR u.first_name ILIKE $2) \
             ORDER BY u.created_at DESC LIMIT 30",
        )
        .bind(crate::services::profile::XP_PER_LEVEL)
        .bind(pattern)
        .fetch_all(&state.db)
        .await
        .map_err(AppError::Database)?
    };

    Ok(Json(rows))
}

#[derive(Debug, Deserialize)]
pub struct AdjustBalanceRequest {
    pub amount: i64,
    #[serde(default)]
    pub reason: String,
}

/// POST /admin/users/:id/balance — начислить (+) или списать (-) CR игроку.
pub async fn adjust_balance_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(target_user_id): Path<Uuid>,
    Json(req): Json<AdjustBalanceRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let (_, admin_tg) = auth::admin_from_header(&state, &headers).await?;
    if req.amount == 0 {
        return Err(AppError::BadRequest("сумма не может быть 0".to_string()));
    }
    let desc = if req.reason.trim().is_empty() {
        format!("Админ-коррекция (admin {})", admin_tg)
    } else {
        format!("Админ: {}", req.reason.trim())
    };

    let bal = if req.amount > 0 {
        credit_balance(
            &state,
            CreditRequest {
                user_id: target_user_id,
                amount: req.amount,
                description: desc,
                idempotency_key: Some(Uuid::new_v4()),
                reference_type: Some("admin_adjust".to_string()),
                reference_id: None,
            },
        )
        .await?
    } else {
        debit_balance(
            &state,
            DebitRequest {
                user_id: target_user_id,
                amount: -req.amount,
                description: desc,
                idempotency_key: Some(Uuid::new_v4()),
                reference_type: Some("admin_adjust".to_string()),
                reference_id: None,
            },
        )
        .await?
    };

    info!("админ {} изменил баланс {} на {}", admin_tg, target_user_id, req.amount);
    if req.amount > 0 {
        let msg = format!("Вам начислено +{} CR от администрации!", req.amount);
        let _ = create_notification(&state, target_user_id, "event", "Пополнение от администрации", &msg, None).await;
        crate::services::notifications::deliver_via_telegram(&state, target_user_id, &format!("💎 {}", msg)).await;
    }
    Ok(Json(serde_json::json!({ "user_id": bal.user_id, "cr": bal.cr })))
}

#[derive(Debug, Deserialize)]
pub struct GiveItemRequest {
    pub item_id: Uuid,
}

/// POST /admin/users/:id/give-item — выдать предмет игроку в инвентарь.
pub async fn give_item_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(target_user_id): Path<Uuid>,
    Json(req): Json<GiveItemRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let (_, admin_tg) = auth::admin_from_header(&state, &headers).await?;
    let item_name: Option<String> = sqlx::query_scalar("SELECT name FROM items WHERE id = $1")
        .bind(req.item_id)
        .fetch_optional(&state.db)
        .await
        .map_err(AppError::Database)?;
    let item_name = item_name.ok_or_else(|| AppError::NotFound("предмет не найден".to_string()))?;

    let inst = create_item_instance(&state, req.item_id, target_user_id, "admin_gift", None).await?;
    let gift_msg = format!("Вам выдан предмет «{}»!", item_name);
    let _ = create_notification(
        &state,
        target_user_id,
        "event",
        "Подарок от администрации",
        &gift_msg,
        None,
    )
    .await;
    crate::services::notifications::deliver_via_telegram(&state, target_user_id, &format!("🎁 {}", gift_msg)).await;

    info!("админ {} выдал предмет {} ({}) игроку {}", admin_tg, item_name, req.item_id, target_user_id);
    Ok(Json(serde_json::json!({
        "instance_id": inst.id,
        "item_name": item_name
    })))
}

#[derive(Debug, Deserialize)]
pub struct BanUserRequest {
    pub banned: bool,
    #[serde(default)]
    pub reason: Option<String>,
}

/// POST /admin/users/:id/ban — заблокировать или разблокировать игрока.
pub async fn ban_user_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(target_user_id): Path<Uuid>,
    Json(req): Json<BanUserRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let (_, admin_tg) = auth::admin_from_header(&state, &headers).await?;
    let target_tg: Option<i64> = sqlx::query_scalar("SELECT telegram_id FROM users WHERE id = $1")
        .bind(target_user_id)
        .fetch_optional(&state.db)
        .await
        .map_err(AppError::Database)?;
    let target_tg = target_tg.ok_or_else(|| AppError::NotFound("пользователь не найден".to_string()))?;

    if req.banned && auth::is_admin_telegram_id(target_tg) {
        return Err(AppError::BadRequest("нельзя забанить администратора".to_string()));
    }

    let reason = if req.banned {
        req.reason.map(|r| r.trim().to_string()).filter(|r| !r.is_empty())
    } else {
        None
    };

    sqlx::query("UPDATE users SET is_banned = $2, ban_reason = $3, updated_at = now() WHERE id = $1")
        .bind(target_user_id)
        .bind(req.banned)
        .bind(&reason)
        .execute(&state.db)
        .await
        .map_err(AppError::Database)?;

    info!("админ {} установил бан={} для игрока {} ({})", admin_tg, req.banned, target_user_id, target_tg);
    Ok(Json(serde_json::json!({
        "user_id": target_user_id,
        "is_banned": req.banned,
        "ban_reason": reason
    })))
}

// ---------- РАССЫЛКА ЧЕРЕЗ БОТА ----------

#[derive(Debug, Deserialize)]
pub struct BroadcastRequest {
    pub text: String,
    #[serde(default)]
    pub include_app_button: bool,
    #[serde(default)]
    pub test_only: bool,
}

/// POST /admin/broadcast — рассылка сообщения всем игрокам (или тест себе) через бота.
pub async fn broadcast_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<BroadcastRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let (_, admin_tg) = auth::admin_from_header(&state, &headers).await?;
    let text = req.text.trim().to_string();
    if text.is_empty() || text.len() > 3500 {
        return Err(AppError::BadRequest(
            "текст рассылки от 1 до 3500 символов".to_string(),
        ));
    }

    let token = std::env::var("TELEGRAM_BOT_TOKEN").unwrap_or_default();
    if token.is_empty() {
        return Err(AppError::Internal("TELEGRAM_BOT_TOKEN не задан".to_string()));
    }

    let targets: Vec<i64> = if req.test_only {
        vec![admin_tg]
    } else {
        sqlx::query_scalar(
            "SELECT telegram_id FROM users WHERE is_banned = false AND is_bot = false ORDER BY created_at ASC",
        )
        .fetch_all(&state.db)
        .await
        .map_err(AppError::Database)?
    };

    let url = format!("https://api.telegram.org/bot{}/sendMessage", token);
    let client = reqwest::Client::new();
    let app_url = std::env::var("APP_BASE_URL").unwrap_or_else(|_| "https://mercant.fun".to_string());

    let mut sent: i64 = 0;
    let mut failed: i64 = 0;

    for (idx, tg_id) in targets.iter().enumerate() {
        let mut body = serde_json::json!({
            "chat_id": tg_id,
            "text": text,
            "disable_web_page_preview": true
        });
        if req.include_app_button {
            body["reply_markup"] = serde_json::json!({
                "inline_keyboard": [[
                    { "text": "Открыть MERCANT", "web_app": { "url": app_url } }
                ]]
            });
        }

        match client.post(&url).json(&body).send().await {
            Ok(resp) => {
                let v: serde_json::Value = resp.json().await.unwrap_or_default();
                if v.get("ok").and_then(|x| x.as_bool()).unwrap_or(false) {
                    sent += 1;
                } else {
                    failed += 1;
                    let desc = v
                        .get("description")
                        .and_then(|x| x.as_str())
                        .unwrap_or("Telegram API error");
                    record_error_log(
                        &state,
                        "bot",
                        "warn",
                        "broadcast/sendMessage",
                        None,
                        desc,
                        "",
                        Some(*tg_id),
                    )
                    .await;
                }
            }
            Err(e) => {
                failed += 1;
                record_error_log(
                    &state,
                    "bot",
                    "error",
                    "broadcast/sendMessage",
                    None,
                    &e.to_string(),
                    "",
                    Some(*tg_id),
                )
                .await;
            }
        }

        if idx + 1 < targets.len() {
            tokio::time::sleep(std::time::Duration::from_millis(40)).await;
        }
    }

    info!(
        "админ {} выполнил рассылку (test_only={}): всего {}, доставлено {}, ошибок {}",
        admin_tg,
        req.test_only,
        targets.len(),
        sent,
        failed
    );

    Ok(Json(serde_json::json!({
        "total": targets.len(),
        "sent": sent,
        "failed": failed,
        "test_only": req.test_only
    })))
}

// ---------- ЛОГИ ОШИБОК ----------

#[derive(Debug, Serialize, FromRow)]
pub struct ErrorLogRow {
    pub id: Uuid,
    pub source: String,
    pub level: String,
    pub endpoint: String,
    pub status_code: Option<i32>,
    pub message: String,
    pub details: String,
    pub telegram_id: Option<i64>,
    pub created_at: DateTime<Utc>,
}

/// Записывает событие ошибки в БД (best-effort, никогда не паникует).
pub async fn record_error_log(
    state: &AppState,
    source: &str,
    level: &str,
    endpoint: &str,
    status_code: Option<i32>,
    message: &str,
    details: &str,
    telegram_id: Option<i64>,
) {
    let msg: String = message.chars().take(1000).collect();
    let det: String = details.chars().take(2000).collect();
    let ep: String = endpoint.chars().take(256).collect();
    let _ = sqlx::query(
        "INSERT INTO error_logs (source, level, endpoint, status_code, message, details, telegram_id) \
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(source)
    .bind(level)
    .bind(ep)
    .bind(status_code)
    .bind(msg)
    .bind(det)
    .bind(telegram_id)
    .execute(&state.db)
    .await;
}

#[derive(Debug, Deserialize)]
pub struct ClientErrorRequest {
    #[serde(default)]
    pub endpoint: String,
    pub message: String,
    #[serde(default)]
    pub details: String,
    #[serde(default)]
    pub telegram_id: Option<i64>,
}

/// POST /errors/client — приём клиентских JS/UI ошибок из Mini App.
pub async fn client_error_handler(
    State(state): State<AppState>,
    Json(req): Json<ClientErrorRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    if !req.message.trim().is_empty() {
        record_error_log(
            &state,
            "frontend",
            "error",
            &req.endpoint,
            None,
            req.message.trim(),
            req.details.trim(),
            req.telegram_id,
        )
        .await;
    }
    Ok(Json(serde_json::json!({ "ok": true })))
}

#[derive(Debug, Deserialize)]
pub struct LogsQuery {
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub min_status: Option<i32>,
}

/// GET /admin/logs — последние 120 логов ошибок для админки.
pub async fn list_logs_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<LogsQuery>,
) -> Result<Json<Vec<ErrorLogRow>>, AppError> {
    auth::admin_from_header(&state, &headers).await?;

    let rows: Vec<ErrorLogRow> = match (q.source.as_deref(), q.min_status) {
        (Some(src), Some(min_s)) if !src.is_empty() => {
            sqlx::query_as(
                "SELECT * FROM error_logs WHERE source = $1 AND COALESCE(status_code, 500) >= $2 \
                 ORDER BY created_at DESC LIMIT 120",
            )
            .bind(src)
            .bind(min_s)
            .fetch_all(&state.db)
            .await
            .map_err(AppError::Database)?
        }
        (Some(src), None) if !src.is_empty() => {
            sqlx::query_as(
                "SELECT * FROM error_logs WHERE source = $1 ORDER BY created_at DESC LIMIT 120",
            )
            .bind(src)
            .fetch_all(&state.db)
            .await
            .map_err(AppError::Database)?
        }
        (_, Some(min_s)) => {
            sqlx::query_as(
                "SELECT * FROM error_logs WHERE COALESCE(status_code, 500) >= $1 \
                 ORDER BY created_at DESC LIMIT 120",
            )
            .bind(min_s)
            .fetch_all(&state.db)
            .await
            .map_err(AppError::Database)?
        }
        _ => {
            sqlx::query_as("SELECT * FROM error_logs ORDER BY created_at DESC LIMIT 120")
                .fetch_all(&state.db)
                .await
                .map_err(AppError::Database)?
        }
    };

    Ok(Json(rows))
}

/// POST /admin/logs/clear — очистить логи ошибок.
pub async fn clear_logs_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, AppError> {
    let (_, admin_tg) = auth::admin_from_header(&state, &headers).await?;
    let res = sqlx::query("DELETE FROM error_logs")
        .execute(&state.db)
        .await
        .map_err(AppError::Database)?;
    info!("админ {} очистил логи ошибок ({} записей)", admin_tg, res.rows_affected());
    Ok(Json(serde_json::json!({ "deleted": res.rows_affected() })))
}
