use crate::errors::AppError;
use crate::AppState;
use serde::Serialize;
use sqlx::FromRow;
use std::collections::HashMap;
use tracing::info;
use uuid::Uuid;

/// Определение достижения с прогрессом пользователя.
#[derive(Debug, Serialize, FromRow)]
pub struct AchievementWithProgress {
    pub id: Uuid,
    pub title: String,
    pub description: Option<String>,
    pub category: String,
    pub max_tier: i32,
    pub tier_requirements: serde_json::Value,
    pub reward_cr: i64,
    pub reward_xp: i64,
    pub is_hidden: bool,
    pub is_active: bool,
    pub current_tier: i32,
    pub progress: i64,
    pub claimed_at: Option<chrono::DateTime<chrono::Utc>>,
}

/// Параметры ступеней из tier_requirements: (шаг, ключ счётчика).
/// Спец-ключи: collections_completed (завершённые коллекции), rare_items_owned (редкие+ предметы).
fn tier_params(req: &serde_json::Value) -> (i64, String) {
    let step = req.get("step").and_then(|v| v.as_i64()).unwrap_or(1).max(1);
    let key = req
        .get("key")
        .and_then(|v| v.as_str())
        .unwrap_or("items_acquired")
        .to_string();
    (step, key)
}

/// Прогресс по ключу: спец-ключи считаются по таблицам, остальные — из user_stats.
async fn achievement_progress(state: &AppState, user_id: Uuid, key: &str) -> Result<i64, AppError> {
    match key {
        "collections_completed" => Ok(sqlx::query_scalar(
            "SELECT count(*) FROM user_collections WHERE user_id = $1 AND is_completed = true",
        )
        .bind(user_id)
        .fetch_one(&state.db)
        .await
        .map_err(|e| AppError::Database(e))?),
        "rare_items_owned" => Ok(sqlx::query_scalar(
            "SELECT count(*) FROM item_instances ii JOIN items i ON i.id = ii.item_id \
             WHERE ii.owner_id = $1 AND i.rarity IN ('rare', 'epic', 'legendary')",
        )
        .bind(user_id)
        .fetch_one(&state.db)
        .await
        .map_err(|e| AppError::Database(e))?),
        _ => Ok(crate::services::userstats::get_stat(state, user_id, key).await),
    }
}

/// Список открытых (не скрытых) достижений с прогрессом из счётчиков действий.
/// Прогресс синхронизируется в user_achievements — там же живёт отметка клейма.
pub async fn list_achievements_with_progress(
    state: &AppState,
    user_id: Uuid,
) -> Result<Vec<AchievementWithProgress>, AppError> {
    let rows = sqlx::query_as::<_, AchievementWithProgress>(
        "SELECT a.id, a.title, a.description, a.category, a.max_tier, a.tier_requirements, a.reward_cr, a.reward_xp, a.is_hidden, a.is_active, COALESCE(ua.current_tier, 0) as current_tier, COALESCE(ua.progress, 0) as progress, ua.claimed_at FROM achievements a LEFT JOIN user_achievements ua ON a.id = ua.achievement_id AND ua.user_id = $1 WHERE a.is_active = true AND a.is_hidden = false ORDER BY a.category, a.title",
    )
    .bind(user_id)
    .fetch_all(&state.db)
    .await?;

    // Прогресс по каждому достижению: считаем из счётчиков и сохраняем
    let mut cache: HashMap<String, i64> = HashMap::new();
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let (step, key) = tier_params(&row.tier_requirements);
        let progress = match cache.get(&key) {
            Some(v) => *v,
            None => {
                let v = achievement_progress(state, user_id, &key).await?;
                cache.insert(key.clone(), v);
                v
            }
        };
        let tier = ((progress / step) as i32).min(row.max_tier.max(0));
        let _ = sqlx::query(
            "INSERT INTO user_achievements (user_id, achievement_id, current_tier, progress) \
             VALUES ($1, $2, $3, $4) \
             ON CONFLICT (user_id, achievement_id) DO UPDATE SET current_tier = EXCLUDED.current_tier, progress = EXCLUDED.progress",
        )
        .bind(user_id)
        .bind(row.id)
        .bind(tier)
        .bind(progress)
        .execute(&state.db)
        .await;
        out.push(AchievementWithProgress {
            current_tier: tier,
            progress,
            ..row
        });
    }

    Ok(out)
}

/// Получение достижения по ID.
pub async fn get_achievement(
    state: &AppState,
    achievement_id: Uuid,
    user_id: Uuid,
) -> Result<AchievementWithProgress, AppError> {
    let achievement: AchievementWithProgress = sqlx::query_as(
        "SELECT a.id, a.title, a.description, a.category, a.max_tier, a.tier_requirements, a.reward_cr, a.reward_xp, a.is_hidden, a.is_active, COALESCE(ua.current_tier, 0) as current_tier, COALESCE(ua.progress, 0) as progress, ua.claimed_at FROM achievements a LEFT JOIN user_achievements ua ON a.id = ua.achievement_id AND ua.user_id = $2 WHERE a.id = $1",
    )
    .bind(achievement_id)
    .bind(user_id)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| AppError::NotFound(format!("достижение с id {} не найдено", achievement_id)))?;

    Ok(achievement)
}

/// Начисление награды за достижение — только при достигнутой ступени и без повторов.
pub async fn claim_achievement_reward(
    state: &AppState,
    user_id: Uuid,
    achievement_id: Uuid,
) -> Result<AchievementReward, AppError> {
    let mut tx = state.db.begin().await?;

    let data: Option<(i64, i64, i32, serde_json::Value)> = sqlx::query_as(
        "SELECT a.reward_cr, a.reward_xp, a.max_tier, a.tier_requirements FROM achievements a WHERE a.id = $1 AND a.is_active = true",
    )
    .bind(achievement_id)
    .fetch_optional(&mut *tx)
    .await?;

    let (reward_cr, reward_xp, max_tier, tier_requirements) = match data {
        Some(d) => d,
        None => {
            tx.rollback().await?;
            return Err(AppError::NotFound(format!(
                "достижение {} не найдено",
                achievement_id
            )));
        }
    };

    // Прогресс и ступень считаем заново из счётчиков — не верим сохранённому
    let (step, key) = tier_params(&tier_requirements);
    let progress = achievement_progress(state, user_id, &key).await?;
    let current_tier = ((progress / step) as i32).min(max_tier.max(0));

    if current_tier == 0 {
        return Err(AppError::BadRequest(format!(
            "условие не выполнено: прогресс {} — награда откроется после первого шага",
            progress
        )));
    }

    // Создаём или обновляем строку прогресса и сразу блокируем её FOR UPDATE
    sqlx::query(
        "INSERT INTO user_achievements (user_id, achievement_id, current_tier, progress) \
         VALUES ($1, $2, $3, $4) \
         ON CONFLICT (user_id, achievement_id) DO UPDATE SET current_tier = EXCLUDED.current_tier, progress = EXCLUDED.progress",
    )
    .bind(user_id)
    .bind(achievement_id)
    .bind(current_tier)
    .bind(progress)
    .execute(&mut *tx)
    .await?;

    let already_claimed: bool = sqlx::query_scalar(
        "SELECT claimed_at IS NOT NULL FROM user_achievements WHERE user_id = $1 AND achievement_id = $2 FOR UPDATE",
    )
    .bind(user_id)
    .bind(achievement_id)
    .fetch_one(&mut *tx)
    .await?;

    if already_claimed {
        return Err(AppError::BadRequest(
            "награда за достижение уже получена".to_string(),
        ));
    }

    // Отмечаем награду как полученную до начисления
    sqlx::query("UPDATE user_achievements SET claimed_at = now() WHERE user_id = $1 AND achievement_id = $2")
        .bind(user_id)
        .bind(achievement_id)
        .execute(&mut *tx)
        .await?;

    // Начисляем CR внутри этой же транзакции
    if reward_cr > 0 {
        crate::services::balances::credit_in_tx(
            &mut tx,
            crate::services::balances::CreditRequest {
                user_id,
                amount: reward_cr,
                description: format!("награда за достижение {}", achievement_id),
                idempotency_key: Some(Uuid::new_v4()),
                reference_type: Some("achievement_reward".to_string()),
                reference_id: Some(achievement_id),
            },
        )
        .await?;
    }

    // Начисляем XP
    if reward_xp > 0 {
        sqlx::query("UPDATE user_profiles SET xp = xp + $1, updated_at = now() WHERE user_id = $2")
            .bind(reward_xp)
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
    }

    tx.commit().await?;

    info!(
        "награда за достижение {} получена пользователем {} (ступень {})",
        achievement_id, user_id, current_tier
    );

    Ok(AchievementReward {
        tier: current_tier,
        cr: reward_cr,
        xp: reward_xp,
    })
}

/// Награда за достижение.
#[derive(Debug, Serialize)]
pub struct AchievementReward {
    pub tier: i32,
    pub cr: i64,
    pub xp: i64,
}

// ---------- HTTP-обработчики ----------

use axum::extract::{Path, State};

/// Обработчик GET+POST /achievements — личность из подписанной сессии.
pub async fn list_achievements_with_progress_handler(
    State(state): State<crate::AppState>,
    headers: axum::http::HeaderMap,
) -> Result<axum::Json<Vec<AchievementWithProgress>>, crate::errors::AppError> {
    let user_id = crate::auth::user_from_header(&state, &headers).await?;
    let achievements = list_achievements_with_progress(&state, user_id).await?;
    Ok(axum::Json(achievements))
}

/// Обработчик GET /achievements/:id.
pub async fn get_achievement_handler(
    State(state): State<crate::AppState>,
    headers: axum::http::HeaderMap,
    Path(achievement_id): Path<Uuid>,
) -> Result<axum::Json<AchievementWithProgress>, crate::errors::AppError> {
    let user_id = crate::auth::user_from_header(&state, &headers).await?;
    let achievement = get_achievement(&state, achievement_id, user_id).await?;
    Ok(axum::Json(achievement))
}

/// Обработчик POST /achievements/:id/claim — награду получает владелец сессии.
pub async fn claim_achievement_reward_handler(
    State(state): State<crate::AppState>,
    headers: axum::http::HeaderMap,
    Path(achievement_id): Path<Uuid>,
) -> Result<axum::Json<AchievementReward>, crate::errors::AppError> {
    let user_id = crate::auth::user_from_header(&state, &headers).await?;
    let reward = claim_achievement_reward(&state, user_id, achievement_id).await?;
    Ok(axum::Json(reward))
}
