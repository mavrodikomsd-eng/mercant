//! Розыгрыши (giveaways): участие игроков, проверка подписки на канал и авто-выбор победителей.

use crate::auth;
use crate::errors::AppError;
use crate::services::balances::{credit_balance, require_service_key, CreditRequest};
use crate::services::items::create_item_instance;
use crate::services::notifications::create_notification;
use crate::services::promos::{ensure_channel_subscribed, post_to_channel};
use crate::AppState;
use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::Json;
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use tracing::{error, info};
use uuid::Uuid;

#[derive(Debug, FromRow)]
struct GiveawayRow {
    id: Uuid,
    title: String,
    description: String,
    prize_type: String,
    prize_cr: i64,
    prize_item_id: Option<Uuid>,
    winners_count: i32,
    ends_at: DateTime<Utc>,
    require_channel_sub: bool,
    status: String,
    created_at: DateTime<Utc>,
    finished_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize)]
pub struct GiveawayPublic {
    pub id: Uuid,
    pub title: String,
    pub description: String,
    pub prize_type: String,
    pub prize_cr: i64,
    pub prize_item_id: Option<Uuid>,
    pub prize_item_name: Option<String>,
    pub winners_count: i32,
    pub participants_count: i64,
    pub ends_at: DateTime<Utc>,
    pub require_channel_sub: bool,
    pub status: String,
    pub created_at: DateTime<Utc>,
    pub finished_at: Option<DateTime<Utc>>,
    pub joined: bool,
    pub is_winner: bool,
    pub winners: Vec<String>,
}

async fn enrich_giveaways(
    state: &AppState,
    rows: Vec<GiveawayRow>,
    viewer_user_id: Option<Uuid>,
) -> Result<Vec<GiveawayPublic>, AppError> {
    let mut out = Vec::with_capacity(rows.len());
    for g in rows {
        let participants_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM giveaway_entries WHERE giveaway_id = $1",
        )
        .bind(g.id)
        .fetch_one(&state.db)
        .await
        .map_err(AppError::Database)?;

        let prize_item_name: Option<String> = if let Some(item_id) = g.prize_item_id {
            sqlx::query_scalar("SELECT name FROM items WHERE id = $1")
                .bind(item_id)
                .fetch_optional(&state.db)
                .await
                .map_err(AppError::Database)?
        } else {
            None
        };

        let (joined, is_winner) = if let Some(uid) = viewer_user_id {
            let entry: Option<(bool,)> = sqlx::query_as(
                "SELECT is_winner FROM giveaway_entries WHERE giveaway_id = $1 AND user_id = $2",
            )
            .bind(g.id)
            .bind(uid)
            .fetch_optional(&state.db)
            .await
            .map_err(AppError::Database)?;
            match entry {
                Some((w,)) => (true, w),
                None => (false, false),
            }
        } else {
            (false, false)
        };

        let winners: Vec<String> = if g.status == "finished" {
            sqlx::query_scalar(
                "SELECT COALESCE(u.username, u.first_name, 'Игрок') \
                 FROM giveaway_entries ge \
                 JOIN users u ON u.id = ge.user_id \
                 WHERE ge.giveaway_id = $1 AND ge.is_winner = true \
                 ORDER BY ge.joined_at",
            )
            .bind(g.id)
            .fetch_all(&state.db)
            .await
            .map_err(AppError::Database)?
        } else {
            Vec::new()
        };

        out.push(GiveawayPublic {
            id: g.id,
            title: g.title,
            description: g.description,
            prize_type: g.prize_type,
            prize_cr: g.prize_cr,
            prize_item_id: g.prize_item_id,
            prize_item_name,
            winners_count: g.winners_count,
            participants_count,
            ends_at: g.ends_at,
            require_channel_sub: g.require_channel_sub,
            status: g.status,
            created_at: g.created_at,
            finished_at: g.finished_at,
            joined,
            is_winner,
            winners,
        });
    }
    Ok(out)
}

/// GET /giveaways — активные и недавние завершённые розыгрыши.
pub async fn list_giveaways_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<GiveawayPublic>>, AppError> {
    let viewer = auth::user_from_header(&state, &headers).await.ok();
    let rows: Vec<GiveawayRow> = sqlx::query_as(
        "SELECT id, title, description, prize_type, prize_cr, prize_item_id, winners_count, ends_at, require_channel_sub, status, created_at, finished_at \
         FROM giveaways \
         WHERE status IN ('active', 'finished') \
         ORDER BY (status = 'active') DESC, ends_at ASC \
         LIMIT 20",
    )
    .fetch_all(&state.db)
    .await
    .map_err(AppError::Database)?;

    Ok(Json(enrich_giveaways(&state, rows, viewer).await?))
}

async fn join_giveaway_core(
    state: &AppState,
    giveaway_id: Uuid,
    user_id: Uuid,
    telegram_id: i64,
) -> Result<serde_json::Value, AppError> {
    let row: Option<GiveawayRow> = sqlx::query_as(
        "SELECT id, title, description, prize_type, prize_cr, prize_item_id, winners_count, ends_at, require_channel_sub, status, created_at, finished_at \
         FROM giveaways WHERE id = $1",
    )
    .bind(giveaway_id)
    .fetch_optional(&state.db)
    .await
    .map_err(AppError::Database)?;

    let g = row.ok_or_else(|| AppError::NotFound("розыгрыш не найден".to_string()))?;
    if g.status != "active" {
        return Err(AppError::BadRequest("розыгрыш уже завершён или отменён".to_string()));
    }
    if g.ends_at <= Utc::now() {
        return Err(AppError::BadRequest("время участия в розыгрыше вышло".to_string()));
    }

    if g.require_channel_sub {
        ensure_channel_subscribed(state, telegram_id).await?;
    }

    let inserted = sqlx::query(
        "INSERT INTO giveaway_entries (giveaway_id, user_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
    )
    .bind(giveaway_id)
    .bind(user_id)
    .execute(&state.db)
    .await
    .map_err(AppError::Database)?;

    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM giveaway_entries WHERE giveaway_id = $1",
    )
    .bind(giveaway_id)
    .fetch_one(&state.db)
    .await
    .map_err(AppError::Database)?;

    let already = inserted.rows_affected() == 0;
    Ok(serde_json::json!({
        "joined": true,
        "already": already,
        "participants_count": count,
        "title": g.title
    }))
}

/// POST /giveaways/:id/join — участие в розыгрыше из Mini App (X-Init-Data).
pub async fn join_giveaway_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, AppError> {
    let (user_id, tg_id) = auth::user_and_tg_from_header(&state, &headers).await?;
    let res = join_giveaway_core(&state, id, user_id, tg_id).await?;
    Ok(Json(res))
}

#[derive(Debug, Deserialize)]
pub struct JoinByTelegramRequest {
    pub telegram_id: i64,
    pub giveaway_id: Uuid,
}

/// POST /giveaways/join-by-telegram — участие через deep-link в боте (X-Service-Key).
pub async fn join_by_telegram_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<JoinByTelegramRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    require_service_key(&headers)?;
    let user_id: Uuid = sqlx::query_scalar("SELECT id FROM users WHERE telegram_id = $1")
        .bind(req.telegram_id)
        .fetch_optional(&state.db)
        .await
        .map_err(AppError::Database)?
        .ok_or_else(|| {
            AppError::NotFound("сначала открой Mini App хотя бы один раз, чтобы зарегистрироваться".to_string())
        })?;
    let res = join_giveaway_core(&state, req.giveaway_id, user_id, req.telegram_id).await?;
    Ok(Json(res))
}

// ---------- ЗАВЕРШЕНИЕ РОЗЫГРЫША И НАГРАЖДЕНИЕ ПОБЕДИТЕЛЕЙ ----------

async fn send_telegram_dm(telegram_id: i64, text: &str) {
    let token = std::env::var("TELEGRAM_BOT_TOKEN").unwrap_or_default();
    if token.is_empty() {
        return;
    }
    let url = format!("https://api.telegram.org/bot{}/sendMessage", token);
    let _ = reqwest::Client::new()
        .post(&url)
        .json(&serde_json::json!({
            "chat_id": telegram_id,
            "text": text,
        }))
        .send()
        .await;
}

/// Выбирает победителей, начисляет призы и переводит розыгрыш в 'finished'.
pub async fn finish_giveaway_by_id(state: &AppState, giveaway_id: Uuid) -> Result<Vec<String>, AppError> {
    let mut tx = state.db.begin().await.map_err(AppError::Database)?;

    let g: Option<GiveawayRow> = sqlx::query_as(
        "SELECT id, title, description, prize_type, prize_cr, prize_item_id, winners_count, ends_at, require_channel_sub, status, created_at, finished_at \
         FROM giveaways WHERE id = $1 FOR UPDATE",
    )
    .bind(giveaway_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    let g = g.ok_or_else(|| AppError::NotFound("розыгрыш не найден".to_string()))?;
    if g.status != "active" {
        return Err(AppError::BadRequest("розыгрыш уже не активен".to_string()));
    }

    let winners: Vec<(Uuid, i64, Option<String>)> = sqlx::query_as(
        "SELECT ge.user_id, u.telegram_id, COALESCE(u.username, u.first_name) \
         FROM giveaway_entries ge \
         JOIN users u ON u.id = ge.user_id \
         WHERE ge.giveaway_id = $1 AND u.is_banned = false \
         ORDER BY random() \
         LIMIT $2",
    )
    .bind(giveaway_id)
    .bind(g.winners_count as i64)
    .fetch_all(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    for (uid, _, _) in &winners {
        sqlx::query(
            "UPDATE giveaway_entries SET is_winner = true WHERE giveaway_id = $1 AND user_id = $2",
        )
        .bind(giveaway_id)
        .bind(uid)
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)?;
    }

    sqlx::query("UPDATE giveaways SET status = 'finished', finished_at = now() WHERE id = $1")
        .bind(giveaway_id)
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)?;

    tx.commit().await.map_err(AppError::Database)?;

    let mut winner_names = Vec::new();
    for (uid, tg_id, name_opt) in winners {
        let label = name_opt.unwrap_or_else(|| format!("id{}", tg_id));
        winner_names.push(label);

        let prize_text = match g.prize_type.as_str() {
            "cr" => {
                // Детерминированный UUID из giveaway_id + user_id — защита от дубля
                let mut bytes = [0u8; 16];
                let a = giveaway_id.as_bytes();
                let b = uid.as_bytes();
                for i in 0..16 {
                    bytes[i] = a[i] ^ b[i];
                }
                let idem = Uuid::from_bytes(bytes);
                if let Err(e) = credit_balance(
                    state,
                    CreditRequest {
                        user_id: uid,
                        amount: g.prize_cr,
                        description: format!("Приз за розыгрыш «{}»", g.title),
                        idempotency_key: Some(idem),
                        reference_type: Some("giveaway".to_string()),
                        reference_id: Some(giveaway_id),
                    },
                )
                .await
                {
                    error!("ошибка выдачи CR победителю розыгрыша {}: {e}", giveaway_id);
                }
                format!("{} CR", g.prize_cr)
            }
            "item" => {
                if let Some(item_id) = g.prize_item_id {
                    let _ = create_item_instance(state, item_id, uid, "giveaway", None).await;
                    let item_name: Option<String> =
                        sqlx::query_scalar("SELECT name FROM items WHERE id = $1")
                            .bind(item_id)
                            .fetch_optional(&state.db)
                            .await
                            .unwrap_or(None);
                    format!("предмет «{}»", item_name.unwrap_or_else(|| "Награда".to_string()))
                } else {
                    "предмет".to_string()
                }
            }
            "premium_month" => {
                let _ = sqlx::query(
                    "UPDATE user_profiles SET premium_until = GREATEST(COALESCE(premium_until, now()), now()) + INTERVAL '30 days' WHERE user_id = $1",
                )
                .bind(uid)
                .execute(&state.db)
                .await;
                "Premium на 30 дней".to_string()
            }
            _ => "приз".to_string(),
        };

        let msg = format!("Ты победил в розыгрыше «{}»! Приз: {}", g.title, prize_text);
        let _ = create_notification(
            state,
            uid,
            "event",
            "Победа в розыгрыше!",
            &msg,
            Some(serde_json::json!({ "giveaway_id": giveaway_id })),
        )
        .await;
        send_telegram_dm(tg_id, &format!("🎉 {}\nОткрой Mini App!", msg)).await;
    }

    info!("розыгрыш {} завершён, победителей: {}", giveaway_id, winner_names.len());
    Ok(winner_names)
}

/// Фоновая проверка: завершает просроченные активные розыгрыши.
pub async fn finish_due_giveaways(state: &AppState) {
    let due: Result<Vec<(Uuid,)>, _> = sqlx::query_as(
        "SELECT id FROM giveaways WHERE status = 'active' AND ends_at <= now() LIMIT 10",
    )
    .fetch_all(&state.db)
    .await;

    if let Ok(rows) = due {
        for (id,) in rows {
            if let Err(e) = finish_giveaway_by_id(state, id).await {
                error!("не удалось завершить розыгрыш {}: {e}", id);
            }
        }
    }
}

// ---------- АДМИНКА РОЗЫГРЫШЕЙ ----------

#[derive(Debug, Deserialize)]
pub struct CreateGiveawayRequest {
    pub title: String,
    #[serde(default)]
    pub description: String,
    /// 'cr' | 'item' | 'premium_month'
    pub prize_type: String,
    #[serde(default)]
    pub prize_cr: i64,
    #[serde(default)]
    pub prize_item_id: Option<Uuid>,
    #[serde(default = "default_winners")]
    pub winners_count: i32,
    #[serde(default = "default_duration_hours")]
    pub duration_hours: i64,
    #[serde(default = "default_true")]
    pub require_channel_sub: bool,
    #[serde(default)]
    pub publish_to_channel: bool,
}

fn default_winners() -> i32 {
    1
}
fn default_duration_hours() -> i64 {
    24
}
fn default_true() -> bool {
    true
}

/// GET /admin/giveaways — все розыгрыши для админки.
pub async fn admin_list_giveaways_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<GiveawayPublic>>, AppError> {
    let (uid, _) = auth::admin_from_header(&state, &headers).await?;
    let rows: Vec<GiveawayRow> = sqlx::query_as(
        "SELECT id, title, description, prize_type, prize_cr, prize_item_id, winners_count, ends_at, require_channel_sub, status, created_at, finished_at \
         FROM giveaways ORDER BY created_at DESC LIMIT 50",
    )
    .fetch_all(&state.db)
    .await
    .map_err(AppError::Database)?;
    Ok(Json(enrich_giveaways(&state, rows, Some(uid)).await?))
}

/// POST /admin/giveaways — создать розыгрыш.
pub async fn admin_create_giveaway_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateGiveawayRequest>,
) -> Result<Json<GiveawayPublic>, AppError> {
    let (uid, tg_id) = auth::admin_from_header(&state, &headers).await?;

    let title = req.title.trim().to_string();
    if title.len() < 3 || title.len() > 160 {
        return Err(AppError::BadRequest("название от 3 до 160 символов".to_string()));
    }
    if req.winners_count < 1 || req.winners_count > 100 {
        return Err(AppError::BadRequest("количество победителей от 1 до 100".to_string()));
    }
    if req.duration_hours < 1 || req.duration_hours > 24 * 60 {
        return Err(AppError::BadRequest("длительность от 1 часа до 60 дней".to_string()));
    }

    match req.prize_type.as_str() {
        "cr" => {
            if req.prize_cr <= 0 {
                return Err(AppError::BadRequest("приз CR должен быть > 0".to_string()));
            }
        }
        "item" => {
            if req.prize_item_id.is_none() {
                return Err(AppError::BadRequest("выбери предмет для приза".to_string()));
            }
        }
        "premium_month" => {}
        _ => return Err(AppError::BadRequest("неизвестный тип приза".to_string())),
    }

    let ends_at = Utc::now() + Duration::hours(req.duration_hours);
    let row: GiveawayRow = sqlx::query_as(
        "INSERT INTO giveaways (title, description, prize_type, prize_cr, prize_item_id, winners_count, ends_at, require_channel_sub, created_by_telegram_id) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) \
         RETURNING id, title, description, prize_type, prize_cr, prize_item_id, winners_count, ends_at, require_channel_sub, status, created_at, finished_at",
    )
    .bind(&title)
    .bind(req.description.trim())
    .bind(&req.prize_type)
    .bind(if req.prize_type == "cr" { req.prize_cr } else { 0 })
    .bind(if req.prize_type == "item" { req.prize_item_id } else { None })
    .bind(req.winners_count)
    .bind(ends_at)
    .bind(req.require_channel_sub)
    .bind(tg_id)
    .fetch_one(&state.db)
    .await
    .map_err(AppError::Database)?;

    info!("админ {} создал розыгрыш {}", tg_id, row.id);
    let mut list = enrich_giveaways(&state, vec![row], Some(uid)).await?;
    let created = list.remove(0);
    if req.publish_to_channel {
        let text = format_giveaway_channel_post(&created);
        if let Err(e) = post_to_channel(&state, &text).await {
            tracing::warn!("автопост розыгрыша {} в канал не удался: {}", created.id, e);
        }
    }
    Ok(Json(created))
}

fn format_giveaway_channel_post(g: &GiveawayPublic) -> String {
    let prize_txt = match g.prize_type.as_str() {
        "cr" => format!("{} CR", g.prize_cr),
        "item" => format!(
            "Предмет «{}»",
            g.prize_item_name.as_deref().unwrap_or("Награда")
        ),
        _ => "Premium на 30 дней".to_string(),
    };
    let desc = if g.description.trim().is_empty() {
        String::new()
    } else {
        format!("{}\n\n", g.description.trim())
    };
    format!(
        "🎉 РОЗЫГРЫШ MERCANT: {}\n\n{}🏆 Приз: {}\n👥 Победителей: {}\n\n👉 Участвовать: https://t.me/mercanteebot?start=gw_{}\n(или в Mini App → Розыгрыши)",
        g.title, desc, prize_txt, g.winners_count, g.id
    )
}

/// POST /admin/giveaways/:id/publish — опубликовать розыгрыш в Telegram-канал от лица бота.
pub async fn admin_publish_giveaway_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, AppError> {
    let (uid, _) = auth::admin_from_header(&state, &headers).await?;
    let row: GiveawayRow = sqlx::query_as(
        "SELECT id, title, description, prize_type, prize_cr, prize_item_id, winners_count, ends_at, require_channel_sub, status, created_at, finished_at \
         FROM giveaways WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(&state.db)
    .await
    .map_err(AppError::Database)?
    .ok_or_else(|| AppError::NotFound("розыгрыш не найден".to_string()))?;
    let mut list = enrich_giveaways(&state, vec![row], Some(uid)).await?;
    let g = list.remove(0);
    let text = format_giveaway_channel_post(&g);
    post_to_channel(&state, &text).await?;
    Ok(Json(serde_json::json!({ "published": true })))
}

/// POST /admin/giveaways/:id/finish — подвести итоги розыгрыша немедленно.
pub async fn admin_finish_giveaway_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, AppError> {
    auth::admin_from_header(&state, &headers).await?;
    let winners = finish_giveaway_by_id(&state, id).await?;
    Ok(Json(serde_json::json!({
        "status": "finished",
        "winners": winners
    })))
}

/// POST /admin/giveaways/:id/cancel — отменить активный розыгрыш.
pub async fn admin_cancel_giveaway_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, AppError> {
    auth::admin_from_header(&state, &headers).await?;
    let res = sqlx::query("UPDATE giveaways SET status = 'cancelled', finished_at = now() WHERE id = $1 AND status = 'active'")
        .bind(id)
        .execute(&state.db)
        .await
        .map_err(AppError::Database)?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("активный розыгрыш не найден".to_string()));
    }
    Ok(Json(serde_json::json!({ "status": "cancelled" })))
}
