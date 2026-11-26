//! Ежедневный бесплатный дроп: раз в 24 часа игрок получает случайный предмет.
//! Редкость — серверный RNG (55/25/15/4.5/0.5%), предмет падает в инвентарь.
//! Это стартовый заработок новичка: продал скупщику → появились CR → пошла торговля.

use crate::auth;
use crate::errors::AppError;
use crate::AppState;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::Json;
use chrono::{DateTime, Utc};
use serde::Serialize;
use uuid::Uuid;

const COOLDOWN_HOURS: i64 = 4;

#[derive(Debug, Serialize)]
pub struct DailyRewardResult {
    pub item_name: String,
    pub rarity: String,
    pub next_claim_at: String,
}

#[derive(Debug, Serialize)]
pub struct DailyStatus {
    pub available: bool,
    pub next_claim_at: Option<String>,
}

fn rarity_from_roll(r: f64) -> &'static str {
    if r < 55.0 {
        "common"
    } else if r < 80.0 {
        "uncommon"
    } else if r < 95.0 {
        "rare"
    } else if r < 99.5 {
        "epic"
    } else {
        "legendary"
    }
}

/// GET /rewards/daily — статус дропа для игрока.
pub async fn daily_status_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<DailyStatus>, AppError> {
    let user_id = auth::user_from_header(&state, &headers).await?;
    let row: Option<(Option<DateTime<Utc>>,)> =
        sqlx::query_as("SELECT last_daily_at FROM user_profiles WHERE user_id = $1")
            .bind(user_id)
            .fetch_optional(&state.db)
            .await
            .map_err(AppError::Database)?;

    let last = row.and_then(|r| r.0);
    let (available, next) = match last {
        Some(t) if Utc::now() < t + chrono::Duration::hours(COOLDOWN_HOURS) => {
            let next = (t + chrono::Duration::hours(COOLDOWN_HOURS)).to_rfc3339();
            (false, Some(next))
        }
        _ => (true, None),
    };
    Ok(Json(DailyStatus { available, next_claim_at: next }))
}

/// POST /rewards/daily — забрать дроп (не чаще раза в 24 часа).
pub async fn daily_claim_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<DailyRewardResult>, AppError> {
    let user_id = auth::user_from_header(&state, &headers).await?;

    let mut tx = state.db.begin().await.map_err(AppError::Database)?;

    // Блокируем профиль игрока внутри транзакции, чтобы параллельные запросы не выдали два предмета
    let last: Option<(Option<DateTime<Utc>>,)> = sqlx::query_as(
        "SELECT last_daily_at FROM user_profiles WHERE user_id = $1 FOR UPDATE",
    )
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(AppError::Database)?;
    if let Some((Some(t),)) = last {
        let ready = t + chrono::Duration::hours(COOLDOWN_HOURS);
        if Utc::now() < ready {
            let mins = (ready - Utc::now()).num_minutes();
            let hours = mins / 60;
            return Err(AppError::BadRequest(format!(
                "Дроп будет доступен через {} ч {} мин",
                hours,
                mins % 60
            )));
        }
    }

    // Взвешенная редкость серверным RNG
    let roll: f64 = sqlx::query_scalar("SELECT random()")
        .fetch_one(&mut *tx)
        .await
        .map_err(AppError::Database)?;
    let rarity = rarity_from_roll(roll * 100.0);

    // Случайный предмет выбранной редкости (исключая просроченные лимитированные)
    let item: Option<(Uuid, String, String)> = sqlx::query_as(
        "SELECT id, name, rarity FROM items WHERE is_active = true AND (available_until IS NULL OR available_until > now()) AND rarity = $1 ORDER BY random() LIMIT 1",
    )
    .bind(rarity)
    .fetch_optional(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    let (item_id, item_name, item_rarity) = item.ok_or_else(|| {
        AppError::Internal(format!("в каталоге нет предметов редкости {rarity}"))
    })?;

    sqlx::query(
        "INSERT INTO item_instances (item_id, owner_id, condition, acquired_from) \
         VALUES ($1, $2, 'new', 'Ежедневный дроп')",
    )
    .bind(item_id)
    .bind(user_id)
    .execute(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    sqlx::query(
        "UPDATE user_profiles SET last_daily_at = now() WHERE user_id = $1",
    )
    .bind(user_id)
    .execute(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    tx.commit().await.map_err(AppError::Database)?;

    crate::services::userstats::bump(&state, user_id, crate::services::userstats::keys::DAILY_DROPS, 1).await;

    let next = (Utc::now() + chrono::Duration::hours(COOLDOWN_HOURS)).to_rfc3339();
    Ok(Json(DailyRewardResult {
        item_name,
        rarity: item_rarity,
        next_claim_at: next,
    }))
}

// ---------- Стрик входов ----------

/// Награда за каждый день стрика: день 1..7 (день 7 и далее = максимум).
pub const STREAK_REWARDS: [i64; 7] = [100, 200, 300, 400, 500, 750, 1000];

/// Статус стрика входов.
#[derive(Debug, Serialize)]
pub struct StreakStatus {
    pub streak: i32,
    pub available: bool,
    pub today_day: i32,
    pub reward_cr: i64,
}

/// Результат клейма стрика.
#[derive(Debug, Serialize)]
pub struct StreakClaimResult {
    pub streak: i32,
    pub reward_cr: i64,
}

async fn streak_row(state: &AppState, user_id: Uuid) -> Result<(i32, Option<DateTime<Utc>>), AppError> {
    let row: Option<(i32, Option<DateTime<Utc>>)> =
        sqlx::query_as("SELECT streak_days, last_streak_at FROM user_profiles WHERE user_id = $1")
            .bind(user_id)
            .fetch_optional(&state.db)
            .await
            .map_err(AppError::Database)?;
    Ok(row.unwrap_or((0, None)))
}

pub fn streak_reward_for_day(day: i32) -> i64 {
    let idx = (day.clamp(1, 7) - 1) as usize;
    STREAK_REWARDS[idx]
}

/// GET /rewards/streak — статус стрика входов.
pub async fn streak_status_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<StreakStatus>, AppError> {
    let user_id = auth::user_from_header(&state, &headers).await?;
    let (streak, last) = streak_row(&state, user_id).await?;

    let today = Utc::now().date_naive();
    let claimed_today = matches!(&last, Some(t) if t.date_naive() == today);
    // Какой день будет у клейма сегодня: продолжение стрика или новый
    let today_day = if claimed_today {
        streak.max(1)
    } else if matches!(&last, Some(t) if t.date_naive() == today - chrono::Duration::days(1)) {
        streak + 1
    } else {
        1
    };
    Ok(Json(StreakStatus {
        streak,
        available: !claimed_today,
        today_day,
        reward_cr: streak_reward_for_day(today_day),
    }))
}

/// POST /rewards/streak — забрать награду за сегодняшний вход (атомарно с FOR UPDATE).
pub async fn streak_claim_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<StreakClaimResult>, AppError> {
    let user_id = auth::user_from_header(&state, &headers).await?;
    let mut tx = state.db.begin().await.map_err(AppError::Database)?;

    let row: Option<(i32, Option<DateTime<Utc>>)> = sqlx::query_as(
        "SELECT streak_days, last_streak_at FROM user_profiles WHERE user_id = $1 FOR UPDATE",
    )
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(AppError::Database)?;
    let (streak, last) = row.unwrap_or((0, None));

    let today = Utc::now().date_naive();
    if matches!(&last, Some(t) if t.date_naive() == today) {
        return Err(AppError::BadRequest(
            "награда за сегодня уже получена — заходи завтра".to_string(),
        ));
    }

    let new_streak = if matches!(&last, Some(t) if t.date_naive() == today - chrono::Duration::days(1)) {
        streak + 1
    } else {
        1
    };
    let reward = streak_reward_for_day(new_streak);

    sqlx::query("UPDATE user_profiles SET streak_days = $2, last_streak_at = now() WHERE user_id = $1")
        .bind(user_id)
        .bind(new_streak)
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)?;

    crate::services::balances::credit_in_tx(
        &mut tx,
        crate::services::balances::CreditRequest {
            user_id,
            amount: reward,
            description: format!("Награда за вход: день {} стрика", new_streak),
            idempotency_key: Some(Uuid::new_v4()),
            reference_type: Some("streak_reward".to_string()),
            reference_id: None,
        },
    )
    .await?;

    tx.commit().await.map_err(AppError::Database)?;

    Ok(Json(StreakClaimResult { streak: new_streak, reward_cr: reward }))
}
