//! Промокоды (валюта CR и скидка на донат Telegram Stars) + проверка подписки на канал.

use crate::auth;
use crate::errors::AppError;
use crate::services::balances::{credit_balance, require_service_key, CreditRequest};
use crate::AppState;
use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::Json;
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use tracing::{info, warn};
use uuid::Uuid;

#[derive(Debug, Serialize, FromRow)]
pub struct PromoCodeRow {
    pub id: Uuid,
    pub code: String,
    pub reward_type: String,
    pub amount_cr: i64,
    pub discount_pct: i32,
    pub max_uses: i32,
    pub uses_count: i32,
    pub require_channel_sub: bool,
    pub expires_at: Option<DateTime<Utc>>,
    pub is_active: bool,
    pub created_by_telegram_id: i64,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct ChannelInfo {
    pub channel_id: String,
    pub channel_link: String,
}

/// Читает настройки Telegram-канала из app_settings (с фолбэком на env PROMO_CHANNEL_ID).
pub async fn get_channel_info(state: &AppState) -> Result<ChannelInfo, AppError> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT key, value FROM app_settings WHERE key IN ('promo_channel', 'promo_channel_link')",
    )
    .fetch_all(&state.db)
    .await
    .map_err(AppError::Database)?;

    let mut channel_id = String::new();
    let mut channel_link = String::new();
    for (k, v) in rows {
        if k == "promo_channel" {
            channel_id = v;
        } else if k == "promo_channel_link" {
            channel_link = v;
        }
    }
    if channel_id.trim().is_empty() {
        channel_id = std::env::var("PROMO_CHANNEL_ID").unwrap_or_default();
    }
    let trimmed = channel_id.trim().to_string();
    if channel_link.trim().is_empty() && trimmed.starts_with('@') {
        channel_link = format!("https://t.me/{}", trimmed.trim_start_matches('@'));
    }
    Ok(ChannelInfo {
        channel_id: trimmed,
        channel_link: channel_link.trim().to_string(),
    })
}

/// Проверяет подписку пользователя на настроенный Telegram-канал через Bot API getChatMember.
/// Если канал ещё не задан — проверка пропускается.
pub async fn ensure_channel_subscribed(state: &AppState, telegram_id: i64) -> Result<(), AppError> {
    let info = get_channel_info(state).await?;
    if info.channel_id.is_empty() {
        return Ok(());
    }
    let token = std::env::var("TELEGRAM_BOT_TOKEN").unwrap_or_default();
    if token.is_empty() {
        return Ok(());
    }

    let url = format!("https://api.telegram.org/bot{}/getChatMember", token);
    let client = reqwest::Client::new();
    let resp = client
        .get(&url)
        .query(&[
            ("chat_id", info.channel_id.as_str()),
            ("user_id", &telegram_id.to_string()),
        ])
        .send()
        .await
        .map_err(|e| {
            warn!("getChatMember сетевая ошибка: {e}");
            AppError::BadRequest("не удалось проверить подписку на канал, попробуй чуть позже".to_string())
        })?;

    let json: serde_json::Value = resp.json().await.map_err(|_| {
        AppError::BadRequest("не удалось прочитать ответ Telegram по подписке".to_string())
    })?;

    if !json.get("ok").and_then(|v| v.as_bool()).unwrap_or(false) {
        let desc = json.get("description").and_then(|v| v.as_str()).unwrap_or("");
        warn!("getChatMember вернул ok=false для {}: {}", info.channel_id, desc);
        return Err(AppError::BadRequest(
            "не удалось проверить подписку — убедись, что бот добавлен админом в канал".to_string(),
        ));
    }

    let status = json
        .pointer("/result/status")
        .and_then(|v| v.as_str())
        .unwrap_or("left");
    let is_member = matches!(status, "creator" | "administrator" | "member")
        || (status == "restricted"
            && json
                .pointer("/result/is_member")
                .and_then(|v| v.as_bool())
                .unwrap_or(false));

    if !is_member {
        let label = if !info.channel_link.is_empty() {
            info.channel_link
        } else {
            info.channel_id
        };
        return Err(AppError::BadRequest(format!(
            "нужна подписка на канал {} — подпишись и попробуй снова",
            label
        )));
    }
    Ok(())
}

/// Публикует сообщение в настроенный Telegram-канал от лица бота.
pub async fn post_to_channel(state: &AppState, text: &str) -> Result<(), AppError> {
    let info = get_channel_info(state).await?;
    if info.channel_id.is_empty() {
        return Err(AppError::BadRequest(
            "канал не настроен в админке (Обзор → Telegram-канал)".to_string(),
        ));
    }
    let token = std::env::var("TELEGRAM_BOT_TOKEN").unwrap_or_default();
    if token.is_empty() {
        return Err(AppError::Internal("TELEGRAM_BOT_TOKEN не задан".to_string()));
    }
    let url = format!("https://api.telegram.org/bot{}/sendMessage", token);
    let resp = reqwest::Client::new()
        .post(&url)
        .json(&serde_json::json!({
            "chat_id": info.channel_id,
            "text": text,
            "disable_web_page_preview": true
        }))
        .send()
        .await
        .map_err(|e| AppError::BadRequest(format!("ошибка сети при отправке в канал: {e}")))?;

    let v: serde_json::Value = resp.json().await.unwrap_or_default();
    if !v.get("ok").and_then(|x| x.as_bool()).unwrap_or(false) {
        let desc = v
            .get("description")
            .and_then(|x| x.as_str())
            .unwrap_or("ошибка Telegram API");
        return Err(AppError::BadRequest(format!(
            "не удалось отправить в канал ({}): проверь, что бот админ канала с правом публикации",
            desc
        )));
    }
    Ok(())
}

pub fn format_promo_channel_post(p: &PromoCodeRow) -> String {
    let reward_line = if p.reward_type == "cr" {
        format!("💰 Награда: +{} CR", p.amount_cr)
    } else {
        format!(
            "⭐ Скидка: -{}% на донат Stars (/topup или /premium)",
            p.discount_pct
        )
    };
    let uses_line = if p.max_uses > 0 {
        format!("📦 Лимит активаций: {}", p.max_uses)
    } else {
        "📦 Лимит активаций: без ограничений".to_string()
    };
    format!(
        "🎁 Новый промокод MERCANT!\n\nКод: {}\n{}\n{}\n\nВводи в Mini App → «Промокод» или командой /promo {} в @mercanteebot",
        p.code, reward_line, uses_line, p.code
    )
}

#[derive(Debug, Deserialize)]
pub struct RedeemPromoRequest {
    pub code: String,
}

#[derive(Debug, Serialize)]
pub struct RedeemPromoResponse {
    pub code: String,
    pub reward_type: String,
    pub amount_cr: i64,
    pub discount_pct: i32,
    pub message: String,
}

async fn redeem_promo_core(
    state: &AppState,
    user_id: Uuid,
    telegram_id: i64,
    raw_code: &str,
) -> Result<RedeemPromoResponse, AppError> {
    let code = raw_code.trim().to_uppercase();
    if code.is_empty() {
        return Err(AppError::BadRequest("введи промокод".to_string()));
    }

    let mut tx = state.db.begin().await.map_err(AppError::Database)?;

    let promo: Option<PromoCodeRow> =
        sqlx::query_as("SELECT * FROM promo_codes WHERE code = $1 FOR UPDATE")
            .bind(&code)
            .fetch_optional(&mut *tx)
            .await
            .map_err(AppError::Database)?;

    let promo = promo.ok_or_else(|| AppError::NotFound("промокод не найден".to_string()))?;

    if !promo.is_active {
        return Err(AppError::BadRequest("промокод отключён".to_string()));
    }
    if matches!(promo.expires_at, Some(t) if t <= Utc::now()) {
        return Err(AppError::BadRequest("срок действия промокода истёк".to_string()));
    }
    if promo.max_uses > 0 && promo.uses_count >= promo.max_uses {
        return Err(AppError::BadRequest("лимит активаций промокода исчерпан".to_string()));
    }

    let already: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM promo_redemptions WHERE promo_id = $1 AND user_id = $2",
    )
    .bind(promo.id)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    if already.is_some() {
        return Err(AppError::BadRequest("ты уже активировал этот промокод".to_string()));
    }

    if promo.require_channel_sub {
        drop(tx);
        ensure_channel_subscribed(state, telegram_id).await?;
        // Повторно открываем транзакцию с блокировкой после сетевой проверки
        return redeem_promo_commit(state, user_id, &code).await;
    }

    drop(tx);
    redeem_promo_commit(state, user_id, &code).await
}

async fn redeem_promo_commit(
    state: &AppState,
    user_id: Uuid,
    code: &str,
) -> Result<RedeemPromoResponse, AppError> {
    let mut tx = state.db.begin().await.map_err(AppError::Database)?;

    let promo: PromoCodeRow =
        sqlx::query_as("SELECT * FROM promo_codes WHERE code = $1 FOR UPDATE")
            .bind(code)
            .fetch_optional(&mut *tx)
            .await
            .map_err(AppError::Database)?
            .ok_or_else(|| AppError::NotFound("промокод не найден".to_string()))?;

    if !promo.is_active {
        return Err(AppError::BadRequest("промокод отключён".to_string()));
    }
    if matches!(promo.expires_at, Some(t) if t <= Utc::now()) {
        return Err(AppError::BadRequest("срок действия промокода истёк".to_string()));
    }
    if promo.max_uses > 0 && promo.uses_count >= promo.max_uses {
        return Err(AppError::BadRequest("лимит активаций промокода исчерпан".to_string()));
    }

    let already: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM promo_redemptions WHERE promo_id = $1 AND user_id = $2",
    )
    .bind(promo.id)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(AppError::Database)?;
    if already.is_some() {
        return Err(AppError::BadRequest("ты уже активировал этот промокод".to_string()));
    }

    let redemption_id = Uuid::new_v4();
    let discount_used = promo.reward_type == "cr";

    sqlx::query(
        "INSERT INTO promo_redemptions (id, promo_id, user_id, discount_used) VALUES ($1, $2, $3, $4)",
    )
    .bind(redemption_id)
    .bind(promo.id)
    .bind(user_id)
    .bind(discount_used)
    .execute(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    sqlx::query("UPDATE promo_codes SET uses_count = uses_count + 1 WHERE id = $1")
        .bind(promo.id)
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)?;

    tx.commit().await.map_err(AppError::Database)?;

    if promo.reward_type == "cr" {
        if let Err(err) = credit_balance(
            state,
            CreditRequest {
                user_id,
                amount: promo.amount_cr,
                description: format!("Промокод {}", promo.code),
                idempotency_key: Some(redemption_id),
                reference_type: Some("promo_code".to_string()),
                reference_id: Some(promo.id),
            },
        )
        .await
        {
            // Откатываем активацию, если начисление не прошло
            let _ = sqlx::query("DELETE FROM promo_redemptions WHERE id = $1")
                .bind(redemption_id)
                .execute(&state.db)
                .await;
            let _ = sqlx::query("UPDATE promo_codes SET uses_count = GREATEST(0, uses_count - 1) WHERE id = $1")
                .bind(promo.id)
                .execute(&state.db)
                .await;
            return Err(err);
        }
        info!("промокод {} активирован пользователем {} (+{} CR)", promo.code, user_id, promo.amount_cr);
        return Ok(RedeemPromoResponse {
            code: promo.code,
            reward_type: promo.reward_type,
            amount_cr: promo.amount_cr,
            discount_pct: 0,
            message: format!("Промокод активирован: +{} CR!", promo.amount_cr),
        });
    }

    info!(
        "промокод {} активирован пользователем {} (скидка {}% на звёзды)",
        promo.code, user_id, promo.discount_pct
    );
    Ok(RedeemPromoResponse {
        code: promo.code,
        reward_type: promo.reward_type,
        amount_cr: 0,
        discount_pct: promo.discount_pct,
        message: format!(
            "Скидка -{}% на донат звёздами активирована! Используй /topup или /premium в боте.",
            promo.discount_pct
        ),
    })
}

/// POST /promos/redeem — активация промокода из Mini App (X-Init-Data).
pub async fn redeem_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<RedeemPromoRequest>,
) -> Result<Json<RedeemPromoResponse>, AppError> {
    let (user_id, tg_id) = auth::user_and_tg_from_header(&state, &headers).await?;
    let res = redeem_promo_core(&state, user_id, tg_id, &req.code).await?;
    Ok(Json(res))
}

#[derive(Debug, Deserialize)]
pub struct RedeemByTelegramRequest {
    pub telegram_id: i64,
    pub code: String,
}

/// POST /promos/redeem-by-telegram — активация промокода из Telegram-бота (X-Service-Key).
pub async fn redeem_by_telegram_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<RedeemByTelegramRequest>,
) -> Result<Json<RedeemPromoResponse>, AppError> {
    require_service_key(&headers)?;
    let user_id: Uuid = sqlx::query_scalar("SELECT id FROM users WHERE telegram_id = $1")
        .bind(req.telegram_id)
        .fetch_optional(&state.db)
        .await
        .map_err(AppError::Database)?
        .ok_or_else(|| {
            AppError::NotFound("сначала открой Mini App хотя бы один раз, чтобы создать аккаунт".to_string())
        })?;
    let res = redeem_promo_core(&state, user_id, req.telegram_id, &req.code).await?;
    Ok(Json(res))
}

#[derive(Debug, Serialize)]
pub struct ActiveDiscountResponse {
    pub redemption_id: Option<Uuid>,
    pub code: Option<String>,
    pub discount_pct: i32,
}

async fn find_active_discount(state: &AppState, user_id: Uuid) -> Result<ActiveDiscountResponse, AppError> {
    let row: Option<(Uuid, String, i32)> = sqlx::query_as(
        "SELECT r.id, p.code, p.discount_pct \
         FROM promo_redemptions r \
         JOIN promo_codes p ON p.id = r.promo_id \
         WHERE r.user_id = $1 AND r.discount_used = false AND p.reward_type = 'stars_discount' \
           AND p.discount_pct > 0 \
         ORDER BY p.discount_pct DESC, r.redeemed_at ASC LIMIT 1",
    )
    .bind(user_id)
    .fetch_optional(&state.db)
    .await
    .map_err(AppError::Database)?;

    Ok(match row {
        Some((id, code, pct)) => ActiveDiscountResponse {
            redemption_id: Some(id),
            code: Some(code),
            discount_pct: pct,
        },
        None => ActiveDiscountResponse {
            redemption_id: None,
            code: None,
            discount_pct: 0,
        },
    })
}

/// GET /promos/my-discount — активная скидка на звёзды (X-Init-Data).
pub async fn my_discount_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<ActiveDiscountResponse>, AppError> {
    let user_id = auth::user_from_header(&state, &headers).await?;
    Ok(Json(find_active_discount(&state, user_id).await?))
}

#[derive(Debug, Deserialize)]
pub struct TgQuery {
    pub telegram_id: i64,
}

/// GET /promos/active-discount-by-telegram — бот забирает активную скидку при показе счёта (X-Service-Key).
pub async fn active_discount_by_telegram_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<TgQuery>,
) -> Result<Json<ActiveDiscountResponse>, AppError> {
    require_service_key(&headers)?;
    let user_id: Option<Uuid> = sqlx::query_scalar("SELECT id FROM users WHERE telegram_id = $1")
        .bind(q.telegram_id)
        .fetch_optional(&state.db)
        .await
        .map_err(AppError::Database)?;
    match user_id {
        Some(uid) => Ok(Json(find_active_discount(&state, uid).await?)),
        None => Ok(Json(ActiveDiscountResponse {
            redemption_id: None,
            code: None,
            discount_pct: 0,
        })),
    }
}

#[derive(Debug, Deserialize)]
pub struct ConsumeDiscountRequest {
    pub redemption_id: Uuid,
}

/// POST /promos/consume-discount — бот гасит скидку после успешного платежа Stars (X-Service-Key).
pub async fn consume_discount_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<ConsumeDiscountRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    require_service_key(&headers)?;
    sqlx::query("UPDATE promo_redemptions SET discount_used = true WHERE id = $1")
        .bind(req.redemption_id)
        .execute(&state.db)
        .await
        .map_err(AppError::Database)?;
    Ok(Json(serde_json::json!({ "consumed": true })))
}

// ---------- АДМИНКА ПРОМОКОДОВ ----------

#[derive(Debug, Deserialize)]
pub struct CreatePromoRequest {
    pub code: String,
    /// 'cr' | 'stars_discount'
    pub reward_type: String,
    #[serde(default)]
    pub amount_cr: i64,
    #[serde(default)]
    pub discount_pct: i32,
    #[serde(default = "default_max_uses")]
    pub max_uses: i32,
    #[serde(default)]
    pub ttl_hours: Option<i64>,
    #[serde(default = "default_true")]
    pub require_channel_sub: bool,
    #[serde(default)]
    pub publish_to_channel: bool,
}

fn default_max_uses() -> i32 {
    1
}
fn default_true() -> bool {
    true
}

/// GET /admin/promos — список всех промокодов.
pub async fn admin_list_promos_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<PromoCodeRow>>, AppError> {
    auth::admin_from_header(&state, &headers).await?;
    let rows: Vec<PromoCodeRow> =
        sqlx::query_as("SELECT * FROM promo_codes ORDER BY created_at DESC LIMIT 100")
            .fetch_all(&state.db)
            .await
            .map_err(AppError::Database)?;
    Ok(Json(rows))
}

/// POST /admin/promos — создать промокод.
pub async fn admin_create_promo_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreatePromoRequest>,
) -> Result<Json<PromoCodeRow>, AppError> {
    let (_, tg_id) = auth::admin_from_header(&state, &headers).await?;

    let code = req.code.trim().to_uppercase();
    if code.len() < 3 || code.len() > 48 || !code.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        return Err(AppError::BadRequest(
            "код должен быть от 3 до 48 символов (латиница, цифры, _ или -)".to_string(),
        ));
    }

    match req.reward_type.as_str() {
        "cr" => {
            if req.amount_cr <= 0 {
                return Err(AppError::BadRequest("сумма CR должна быть > 0".to_string()));
            }
        }
        "stars_discount" => {
            if req.discount_pct < 1 || req.discount_pct > 90 {
                return Err(AppError::BadRequest("скидка на звёзды должна быть от 1% до 90%".to_string()));
            }
        }
        _ => {
            return Err(AppError::BadRequest(
                "тип промокода должен быть 'cr' или 'stars_discount'".to_string(),
            ));
        }
    }

    if req.max_uses < 0 {
        return Err(AppError::BadRequest("лимит активаций не может быть < 0".to_string()));
    }

    let expires_at = req
        .ttl_hours
        .filter(|&h| h > 0)
        .map(|h| Utc::now() + Duration::hours(h));

    let exists: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM promo_codes WHERE code = $1")
        .bind(&code)
        .fetch_optional(&state.db)
        .await
        .map_err(AppError::Database)?;
    if exists.is_some() {
        return Err(AppError::BadRequest("промокод с таким именем уже существует".to_string()));
    }

    let row: PromoCodeRow = sqlx::query_as(
        "INSERT INTO promo_codes (code, reward_type, amount_cr, discount_pct, max_uses, require_channel_sub, expires_at, created_by_telegram_id) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING *",
    )
    .bind(&code)
    .bind(&req.reward_type)
    .bind(if req.reward_type == "cr" { req.amount_cr } else { 0 })
    .bind(if req.reward_type == "stars_discount" { req.discount_pct } else { 0 })
    .bind(req.max_uses)
    .bind(req.require_channel_sub)
    .bind(expires_at)
    .bind(tg_id)
    .fetch_one(&state.db)
    .await
    .map_err(AppError::Database)?;

    info!("админ {} создал промокод {}", tg_id, row.code);
    if req.publish_to_channel {
        let text = format_promo_channel_post(&row);
        if let Err(e) = post_to_channel(&state, &text).await {
            warn!("автопост промокода {} в канал не удался: {}", row.code, e);
        }
    }
    Ok(Json(row))
}

/// POST /admin/promos/:id/publish — опубликовать промокод в Telegram-канал от лица бота.
pub async fn admin_publish_promo_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, AppError> {
    auth::admin_from_header(&state, &headers).await?;
    let row: PromoCodeRow = sqlx::query_as("SELECT * FROM promo_codes WHERE id = $1")
        .bind(id)
        .fetch_optional(&state.db)
        .await
        .map_err(AppError::Database)?
        .ok_or_else(|| AppError::NotFound("промокод не найден".to_string()))?;
    let text = format_promo_channel_post(&row);
    post_to_channel(&state, &text).await?;
    Ok(Json(serde_json::json!({ "published": true })))
}

/// POST /admin/promos/:id/toggle — включить или отключить промокод.
pub async fn admin_toggle_promo_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<PromoCodeRow>, AppError> {
    auth::admin_from_header(&state, &headers).await?;
    let row: PromoCodeRow = sqlx::query_as(
        "UPDATE promo_codes SET is_active = NOT is_active WHERE id = $1 RETURNING *",
    )
    .bind(id)
    .fetch_optional(&state.db)
    .await
    .map_err(AppError::Database)?
    .ok_or_else(|| AppError::NotFound("промокод не найден".to_string()))?;
    Ok(Json(row))
}
