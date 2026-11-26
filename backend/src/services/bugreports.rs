//! Баг-баунти: игроки находят и сообщают об ошибках, владелец подтверждает и назначает награду CR.
//! Поток: игрок шлёт отчёт (X-Init-Data) → статус new → владелец смотрит через
//! GET /admin/bug-reports (X-Service-Key) → награда начисляется сервисным ключом
//! через /balances/credit-by-telegram, отчёт помечается approved.

use crate::auth;
use crate::errors::AppError;
use crate::AppState;
use axum::http::HeaderMap;
use axum::extract::State;
use axum::Json;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use tracing::info;
use uuid::Uuid;

#[derive(Debug, Serialize, FromRow)]
pub struct BugReport {
    pub id: Uuid,
    pub user_id: Uuid,
    pub telegram_id: i64,
    pub username: Option<String>,
    pub description: String,
    pub status: String, // new | approved | rejected | rewarded
    pub reward_cr: i64,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreateBugReportRequest {
    pub kind: Option<String>,
    pub description: String,
}

/// POST /feedback/bug — игрок отправляет отчёт об ошибке (с подписанной сессией).
pub async fn create_bug_report_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateBugReportRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let user_id = auth::user_from_header(&state, &headers).await?;
    let description = req.description.trim().to_string();
    if description.len() < 10 {
        return Err(AppError::BadRequest(
            "опиши проблему подробнее — минимум 10 символов".to_string(),
        ));
    }
    if description.len() > 2000 {
        return Err(AppError::BadRequest(
            "слишком длинный отчёт — до 2000 символов".to_string(),
        ));
    }

    // Анти-спам: не больше одного отчёта в 10 минут от игрока
    let last: Option<(Option<DateTime<Utc>>,)> =
        sqlx::query_as("SELECT max(created_at) FROM bug_reports WHERE user_id = $1")
            .bind(user_id)
            .fetch_optional(&state.db)
            .await
            .map_err(AppError::Database)?;
    if let Some((Some(t),)) = last {
        let mins_left = 10 - (Utc::now() - t).num_minutes();
        if mins_left > 0 {
            return Err(AppError::BadRequest(format!(
                "следующий отчёт можно отправить через {} мин — не спами",
                mins_left
            )));
        }
    }

    let kind_raw = req.kind.clone().unwrap_or_else(|| "bug".to_string());
    let kind = match kind_raw.as_str() {
        "bug" | "idea" | "complaint" | "other" => kind_raw,
        _ => "other".to_string(),
    };
    let report: (Uuid, String) = sqlx::query_as(
        "INSERT INTO bug_reports (user_id, kind, description) VALUES ($1, $2, $3) RETURNING id, status",
    )
    .bind(user_id)
    .bind(&kind)
    .bind(&description)
    .fetch_one(&state.db)
    .await
    .map_err(AppError::Database)?;

    info!(
        "новая обратная связь {} (тип {}) от пользователя {}",
        report.0, kind, user_id
    );

    Ok(Json(serde_json::json!({
        "id": report.0,
        "status": report.1,
        "message": "Отчёт принят. Если баг подтвердится — начислим CR."
    })))
}

/// GET /admin/bug-reports — список отчётов для владельца (X-Service-Key или админ через X-Init-Data).
pub async fn list_bug_reports_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<BugReport>>, AppError> {
    require_admin_or_service(&state, &headers).await?;

    let rows: Vec<BugReport> = sqlx::query_as(
        "SELECT r.*, u.telegram_id, u.username FROM bug_reports r \
         JOIN users u ON u.id = r.user_id \
         WHERE r.status IN ('new', 'approved') ORDER BY r.created_at DESC",
    )
    .fetch_all(&state.db)
    .await
    .map_err(AppError::Database)?;

    Ok(Json(rows))
}

async fn require_admin_or_service(state: &AppState, headers: &HeaderMap) -> Result<(), AppError> {
    if headers.contains_key("X-Init-Data") {
        if auth::admin_from_header(state, headers).await.is_ok() {
            return Ok(());
        }
    }
    require_service_key(headers)
}

fn require_service_key(headers: &HeaderMap) -> Result<(), AppError> {
    let expected = std::env::var("SERVICE_API_KEY").unwrap_or_default();
    let provided = headers
        .get("X-Service-Key")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if expected.is_empty() {
        return Err(AppError::Internal(
            "SERVICE_API_KEY не задан на сервере".to_string(),
        ));
    }
    let mismatch = if provided.len() != expected.len() {
        true
    } else {
        provided
            .bytes()
            .zip(expected.bytes())
            .fold(0u8, |acc, (x, y)| acc | (x ^ y))
            != 0
    };
    if mismatch {
        return Err(AppError::Unauthorized(
            "доступ только для доверенных служб".to_string(),
        ));
    }
    Ok(())
}

/// POST /admin/feedback/reward — владелец подтверждает отчёт и назначает награду CR (сервисный ключ).
#[derive(Debug, Deserialize)]
pub struct RewardFeedbackRequest {
    pub report_id: Uuid,
    pub reward_cr: i64,
}

pub async fn reward_feedback_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<RewardFeedbackRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    require_admin_or_service(&state, &headers).await?;
    if req.reward_cr <= 0 {
        return Err(AppError::BadRequest(
            "награда должна быть положительной".to_string(),
        ));
    }

    let mut tx = state.db.begin().await.map_err(AppError::Database)?;

    let row: Option<(Uuid, String)> = sqlx::query_as(
        "SELECT user_id, status FROM bug_reports WHERE id = $1 FOR UPDATE",
    )
    .bind(req.report_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    let (user_id, status) = row.ok_or_else(|| {
        AppError::NotFound("отчёт не найден".to_string())
    })?;
    if status == "rewarded" {
        tx.rollback().await.map_err(AppError::Database)?;
        return Err(AppError::BadRequest("за этот отчёт награда уже выдана".to_string()));
    }

    // Идемпотентная награда: idempotency_key = id отчёта
    use crate::services::balances::{credit_balance, CreditRequest};
    let balance_after = credit_balance(
        &state,
        CreditRequest {
            user_id,
            amount: req.reward_cr,
            description: format!("Баунти за отчёт {}", req.report_id),
            idempotency_key: Some(req.report_id),
            reference_type: Some("bug_bounty".to_string()),
            reference_id: Some(req.report_id),
        },
    )
    .await?
    .cr;

    sqlx::query("UPDATE bug_reports SET status = 'rewarded', reward_cr = $1 WHERE id = $2")
        .bind(req.reward_cr)
        .bind(req.report_id)
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)?;

    tx.commit().await.map_err(AppError::Database)?;

    let msg = format!("Ваш отчёт принят! Начислена награда: +{} CR.", req.reward_cr);
    let _ = crate::services::notifications::create_notification(
        &state,
        user_id,
        "feedback",
        "Награда за баг-репорт",
        &msg,
        None,
    )
    .await;
    crate::services::notifications::deliver_via_telegram(&state, user_id, &format!("🛠 {}", msg)).await;

    Ok(Json(serde_json::json!({
        "status": "rewarded",
        "reward_cr": req.reward_cr,
        "balance_after": balance_after
    })))
}

#[derive(Debug, Deserialize)]
pub struct RejectFeedbackRequest {
    pub report_id: Uuid,
}

/// POST /admin/feedback/reject — отклонить отчёт об ошибке.
pub async fn reject_feedback_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<RejectFeedbackRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    require_admin_or_service(&state, &headers).await?;
    let res = sqlx::query("UPDATE bug_reports SET status = 'rejected' WHERE id = $1 AND status IN ('new', 'approved')")
        .bind(req.report_id)
        .execute(&state.db)
        .await
        .map_err(AppError::Database)?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("отчёт не найден или уже обработан".to_string()));
    }
    Ok(Json(serde_json::json!({ "status": "rejected" })))
}
