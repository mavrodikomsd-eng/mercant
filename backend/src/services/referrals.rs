//! Реферальная система: пригласителю 2500 CR, новому игроку 500 CR.
//! Ссылка игрока: t.me/<bot>?start=ref_<его_telegram_id>.
//! Бот при /start ref_* вызывает POST /rewards/referral с сервисным ключом.

use crate::auth;
use crate::errors::AppError;
use crate::AppState;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::Json;
use serde::Deserialize;
use serde::Serialize;
use uuid::Uuid;

const INVITER_REWARD: i64 = 2500;
const OPENER_REWARD: i64 = 500;

#[derive(Debug, Deserialize)]
pub struct ReferralClaimRequest {
    pub new_telegram_id: i64,
    pub new_username: Option<String>,
    pub new_first_name: Option<String>,
    pub inviter_telegram_id: i64,
}

#[derive(Debug, Serialize)]
pub struct ReferralResult {
    pub inviter_reward: i64,
    pub opener_reward: i64,
    pub already_referred: bool,
}

/// POST /rewards/referral — вызывается ботом (сервисный ключ) при /start ref_*.
pub async fn claim_referral_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<ReferralClaimRequest>,
) -> Result<Json<ReferralResult>, AppError> {
    // Только доверенные службы (бот) — иначе можно накрутить рефералов POST-запросами.
    let expected = std::env::var("SERVICE_API_KEY").unwrap_or_default();
    let provided = headers
        .get("X-Service-Key")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if expected.is_empty()
        || provided.len() != expected.len()
        || provided
            .bytes()
            .zip(expected.bytes())
            .fold(0u8, |acc, (x, y)| acc | (x ^ y))
            != 0
    {
        return Err(AppError::Unauthorized(
            "доступ только для доверенных служб".to_string(),
        ));
    }

    if req.new_telegram_id == req.inviter_telegram_id {
        return Err(AppError::BadRequest(
            "нельзя пригласить самого себя".to_string(),
        ));
    }

    // Регистрируем нового игрока (если он ещё не в базе — это его первый вход)
    let new_user: Option<(Uuid,)> =
        sqlx::query_as("SELECT id FROM users WHERE telegram_id = $1")
            .bind(req.new_telegram_id)
            .fetch_optional(&state.db)
            .await
            .map_err(AppError::Database)?;

    let new_id = match new_user {
        Some((id,)) => id,
        None => {
            let id = Uuid::new_v4();
            sqlx::query(
                "INSERT INTO users (id, telegram_id, username, first_name, language_code, is_bot) VALUES ($1, $2, $3, $4, $5, false)",
            )
            .bind(id)
            .bind(req.new_telegram_id)
            .bind(&req.new_username)
            .bind(&req.new_first_name)
            .bind("ru")
            .execute(&state.db)
            .await
            .map_err(AppError::Database)?;
            id
        }
    };

    // Профиль нового игрока
    sqlx::query(
        "INSERT INTO user_profiles (user_id, level, xp, rep) SELECT $1, 1, 0, 0 WHERE NOT EXISTS (SELECT 1 FROM user_profiles WHERE user_id = $1)",
    )
    .bind(new_id)
    .execute(&state.db)
    .await
    .map_err(AppError::Database)?;

    sqlx::query("INSERT INTO balances (user_id, cr) SELECT $1, 0 WHERE NOT EXISTS (SELECT 1 FROM balances WHERE user_id = $1)")
        .bind(new_id)
        .execute(&state.db)
        .await
        .map_err(AppError::Database)?;

    // Инвайтер
    let inviter: Option<(Uuid,)> =
        sqlx::query_as("SELECT id FROM users WHERE telegram_id = $1")
            .bind(req.inviter_telegram_id)
            .fetch_optional(&state.db)
            .await
            .map_err(AppError::Database)?;
    let (inviter_id,) = inviter.ok_or_else(|| {
        AppError::NotFound("пригласитель ещё не зарегистрирован в игре".to_string())
    })?;

    if inviter_id == new_id {
        return Err(AppError::BadRequest(
            "нельзя пригласить самого себя".to_string(),
        ));
    }

    // Анти-абьюз: у нового игрока referrer_id ставится один раз и навсегда
    let already: Option<(Uuid,)> = sqlx::query_as(
        "SELECT referrer_id FROM user_profiles WHERE user_id = $1 AND referrer_id IS NOT NULL",
    )
    .bind(new_id)
    .fetch_optional(&state.db)
    .await
    .map_err(AppError::Database)?;

    if already.is_some() {
        return Ok(Json(ReferralResult {
            inviter_reward: 0,
            opener_reward: 0,
            already_referred: true,
        }));
    }

    let mut tx = state.db.begin().await.map_err(AppError::Database)?;

    sqlx::query("UPDATE user_profiles SET referrer_id = $1 WHERE user_id = $2 AND referrer_id IS NULL")
        .bind(inviter_id)
        .bind(new_id)
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)?;

    sqlx::query("UPDATE user_profiles SET ref_earned_cr = ref_earned_cr + $1 WHERE user_id = $2")
        .bind(INVITER_REWARD)
        .bind(inviter_id)
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)?;

    crate::services::balances::credit_balance(
        &state,
        crate::services::balances::CreditRequest {
            user_id: inviter_id,
            amount: INVITER_REWARD,
            description: format!("Реферал: новый игрок по твоей ссылке"),
            idempotency_key: Some(Uuid::new_v4()),
            reference_type: Some("referral".to_string()),
            reference_id: Some(new_id),
        },
    )
    .await?;

    crate::services::balances::credit_balance(
        &state,
        crate::services::balances::CreditRequest {
            user_id: new_id,
            amount: OPENER_REWARD,
            description: "Бонус за приглашение в игру".to_string(),
            idempotency_key: Some(Uuid::new_v4()),
            reference_type: Some("referral".to_string()),
            reference_id: Some(new_id),
        },
    )
    .await?;

    tx.commit().await.map_err(AppError::Database)?;

    Ok(Json(ReferralResult {
        inviter_reward: INVITER_REWARD,
        opener_reward: OPENER_REWARD,
        already_referred: false,
    }))
}

#[derive(Debug, Serialize)]
pub struct ReferralStats {
    pub invited: i64,
    pub earned_cr: i64,
}

/// GET /rewards/referral — статистика приглашений игрока.
pub async fn referral_stats_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<ReferralStats>, AppError> {
    let user_id = auth::user_from_header(&state, &headers).await?;

    let invited: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM user_profiles WHERE referrer_id = $1",
    )
    .bind(user_id)
    .fetch_one(&state.db)
    .await
    .map_err(AppError::Database)?;

    let earned: i64 = sqlx::query_scalar(
        "SELECT COALESCE(ref_earned_cr, 0) FROM user_profiles WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_one(&state.db)
    .await
    .map_err(AppError::Database)?;

    Ok(Json(ReferralStats { invited, earned_cr: earned }))
}
