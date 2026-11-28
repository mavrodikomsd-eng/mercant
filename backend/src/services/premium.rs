//! Premium за звёзды Telegram: статус, активация (вызывает бот после успешного платежа).
//! premium_until: null = нет, дата = активен до неё, 'infinity' = навсегда.
//! Привилегии: корона в топе, титул, комиссия рынка 3% (вместо 5%), витрина и прочее — на фронте.

use crate::auth;
use crate::errors::AppError;
use crate::AppState;
use axum::http::HeaderMap;
use axum::{extract::State, Json};
use chrono::{DateTime, Datelike, Utc};
use serde::Deserialize;
use serde::Serialize;
use sqlx::FromRow;
use tracing::info;
use uuid::Uuid;

/// Активен ли премиум у игрока (SQL-выражение; infinity > now() = true).
pub const PREMIUM_ACTIVE_SQL: &str = "(p.premium_until IS NOT NULL AND p.premium_until > now())";

#[derive(Debug, Deserialize)]
pub struct ActivateByTelegramHttpRequest {
    pub telegram_id: i64,
    /// month | year | life
    pub plan: String,
    pub charge_id: String,
    pub idempotency_key: Uuid,
}

#[derive(Debug, Serialize)]
pub struct ActivateResult {
    pub active: bool,
    pub premium_until: Option<String>,
}

async fn premium_status_row(state: &AppState, user_id: Uuid) -> Result<Option<DateTime<Utc>>, AppError> {
    sqlx::query_as::<_, (Option<DateTime<Utc>>,)>("SELECT premium_until FROM user_profiles WHERE user_id = $1")
        .bind(user_id)
        .fetch_one(&state.db)
        .await
        .map_err(AppError::Database)
        .map(|(t,)| t)
}

/// POST /premium/activate-by-telegram — бот после successful_payment со payload premium:plan.
pub async fn activate_by_telegram_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<ActivateByTelegramHttpRequest>,
) -> Result<Json<ActivateResult>, AppError> {
    crate::services::balances::require_service_key(&headers)?;

    let user_id: Option<(Uuid,)> =
        sqlx::query_as("SELECT id FROM users WHERE telegram_id = $1")
            .bind(req.telegram_id)
            .fetch_optional(&state.db)
            .await
            .map_err(AppError::Database)?;
    let (user_id,) = user_id.ok_or_else(|| {
        AppError::NotFound("пользователь не найден — сначала открой Mini App".to_string())
    })?;

    // Идемпотентность: повторная доставка апдейта не продлит подписку второй раз
    let used: Option<(Uuid,)> = sqlx::query_as(
        "SELECT idempotency_key FROM transactions WHERE idempotency_key = $1",
    )
    .bind(req.idempotency_key)
    .fetch_optional(&state.db)
    .await
    .map_err(AppError::Database)?;
    if used.is_some() {
        let cur = premium_status_row(&state, user_id).await?;
        return Ok(Json(ActivateResult {
            active: true,
            premium_until: cur.map(|t| t.to_rfc3339()),
        }));
    }

    let extend = match req.plan.as_str() {
        "month" => "INTERVAL '30 days'",
        "year" => "INTERVAL '365 days'",
        "life" => "INTERVAL '0 days'",
        _ => {
            return Err(AppError::BadRequest(
                "неизвестный план premium".to_string(),
            ))
        }
    };

    if req.plan == "life" {
        sqlx::query("UPDATE user_profiles SET premium_until = 'infinity'::timestamptz WHERE user_id = $1")
            .bind(user_id)
            .execute(&state.db)
            .await
            .map_err(AppError::Database)?;
    } else {
        // Продлеваем от текущего срока (не теряем неизрасходованные дни)
        sqlx::query(&format!(
            "UPDATE user_profiles SET premium_until = GREATEST(COALESCE(premium_until, now()), now()) + {} WHERE user_id = $1",
            extend
        ))
        .bind(user_id)
        .execute(&state.db)
        .await
        .map_err(AppError::Database)?;
    }

    // Журнал операции с charge_id — и защита от повторов, и аудит
    let until: Option<DateTime<Utc>> = premium_status_row(&state, user_id).await?;

    sqlx::query(
        "INSERT INTO transactions (id, user_id, type, amount, balance_after, idempotency_key, reference_type, reference_id, description) \
         VALUES (gen_random_uuid(), $1, 'premium', 0, (SELECT cr FROM balances WHERE user_id = $1), $2, 'premium', NULL, $3)",
    )
    .bind(user_id)
    .bind(req.idempotency_key)
    .bind(format!(
        "Premium {} (charge {})",
        req.plan, req.charge_id
    ))
    .execute(&state.db)
    .await
    .map_err(AppError::Database)?;

    info!("premium {}: активирован для пользователя {}", req.plan, user_id);

    Ok(Json(ActivateResult {
        active: true,
        premium_until: until.map(|t| t.to_rfc3339()),
    }))
}

/// Ответ GET /premium/status.
#[derive(Debug, Serialize)]
pub struct PremiumStatus {
    pub active: bool,
    pub lifetime: bool,
    pub until: Option<String>,
}

/// GET /premium/status — свой статус (личность из X-Init-Data).
pub async fn status_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<PremiumStatus>, AppError> {
    let user_id = auth::user_from_header(&state, &headers).await?;
    let row = premium_status_row(&state, user_id).await?;
    let active = matches!(&row, Some(t) if *t > Utc::now());
    let lifetime = matches!(&row, Some(t) if t.year() >= 9000);
    Ok(Json(PremiumStatus {
        active,
        lifetime,
        until: row.filter(|t| *t > Utc::now()).map(|t| t.to_rfc3339()),
    }))
}

/// Запрос POST /support/invoice — создание счёта Telegram Stars на добровольную поддержку проекта.
#[derive(Debug, Deserialize)]
pub struct SupportInvoiceRequest {
    pub stars: i64,
}

#[derive(Debug, Serialize)]
pub struct SupportInvoiceResponse {
    pub invoice_link: String,
}

/// POST /support/invoice — создаёт ссылку на счёт Telegram Stars (`XTR`) для `WebApp.openInvoice`.
pub async fn create_support_invoice_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<SupportInvoiceRequest>,
) -> Result<Json<SupportInvoiceResponse>, AppError> {
    let user_id = auth::user_from_header(&state, &headers).await?;
    if !(1..=10_000).contains(&req.stars) {
        return Err(AppError::BadRequest(
            "сумма поддержки должна быть от 1 до 10 000 ⭐".to_string(),
        ));
    }
    let token = std::env::var("TELEGRAM_BOT_TOKEN").unwrap_or_default();
    if token.is_empty() {
        return Err(AppError::Internal(
            "TELEGRAM_BOT_TOKEN не задан".to_string(),
        ));
    }

    let url = format!("https://api.telegram.org/bot{}/createInvoiceLink", token);
    let body = serde_json::json!({
        "title": "Поддержка проекта MERCANT",
        "description": format!("Добровольная поддержка развития игры и сервера ({}⭐)", req.stars),
        "payload": format!("support:{}:{}", user_id, req.stars),
        "currency": "XTR",
        "prices": [{ "label": format!("Поддержка {}⭐", req.stars), "amount": req.stars }],
    });

    let resp = reqwest::Client::new()
        .post(&url)
        .json(&body)
        .send()
        .await
        .map_err(|e| AppError::Internal(format!("ошибка Telegram API: {e}")))?;

    let v: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| AppError::Internal(format!("ответ Telegram API: {e}")))?;

    let invoice_link = v
        .get("result")
        .and_then(|r| r.as_str())
        .map(str::to_string)
        .ok_or_else(|| {
            let desc = v
                .get("description")
                .and_then(|d| d.as_str())
                .unwrap_or("не удалось создать счёт");
            AppError::Internal(format!("Telegram createInvoiceLink: {desc}"))
        })?;

    Ok(Json(SupportInvoiceResponse { invoice_link }))
}
