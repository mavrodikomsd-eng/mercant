use crate::errors::AppError;
use crate::AppState;
use serde::Serialize;
use sqlx::FromRow;
use tracing::info;
use uuid::Uuid;

/// Задание.
#[derive(Debug, Serialize, FromRow)]
pub struct Quest {
    pub id: Uuid,
    pub title: String,
    pub description: Option<String>,
    pub r#type: String,
    pub target_value: i64,
    pub reward_cr: i64,
    pub reward_xp: i64,
    pub reward_item_id: Option<Uuid>,
    pub starts_at: chrono::DateTime<chrono::Utc>,
    pub ends_at: chrono::DateTime<chrono::Utc>,
    pub is_active: bool,
    pub sort_order: i32,
    pub created_at: chrono::DateTime<chrono::Utc>,
    /// Ключ счётчика user_stats для проверки выполнения (NULL = без проверки).
    pub stat_key: Option<String>,
}

/// Задание с прогрессом конкретного игрока.
#[derive(Debug, Serialize, FromRow)]
pub struct QuestWithProgress {
    #[serde(flatten)]
    #[sqlx(flatten)]
    pub quest: Quest,
    pub progress: i64,
    pub claimed: bool,
}

/// Список активных заданий (без привязки к игроку).
pub async fn list_active_quests(state: &AppState) -> Result<Vec<Quest>, AppError> {
    let now = chrono::Utc::now();
    let rows = sqlx::query_as::<_, Quest>(
        "SELECT * FROM quests WHERE is_active = true AND starts_at <= $1 AND ends_at >= $1 ORDER BY sort_order",
    )
    .bind(now)
    .fetch_all(&state.db)
    .await
    .map_err(|e| AppError::Database(e))?;

    Ok(rows)
}

/// Активные задания с прогрессом игрока: счётчик из user_stats + отметка клейма.
pub async fn list_active_quests_with_progress(
    state: &AppState,
    user_id: Uuid,
) -> Result<Vec<QuestWithProgress>, AppError> {
    let now = chrono::Utc::now();
    let rows = sqlx::query_as::<_, QuestWithProgress>(
        "SELECT q.*, COALESCE(us.value, 0) AS progress, (uq.quest_id IS NOT NULL) AS claimed \
         FROM quests q \
         LEFT JOIN user_stats us ON us.user_id = $1 AND us.key = q.stat_key \
         LEFT JOIN user_quests uq ON uq.user_id = $1 AND uq.quest_id = q.id \
         WHERE q.is_active = true AND q.starts_at <= $2 AND q.ends_at >= $2 \
         ORDER BY q.sort_order",
    )
    .bind(user_id)
    .bind(now)
    .fetch_all(&state.db)
    .await
    .map_err(|e| AppError::Database(e))?;

    Ok(rows)
}

/// Получение задания по ID.
pub async fn get_quest(state: &AppState, quest_id: Uuid) -> Result<Quest, AppError> {
    let quest: Quest = sqlx::query_as("SELECT * FROM quests WHERE id = $1")
        .bind(quest_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| AppError::Database(e))?
        .ok_or_else(|| AppError::NotFound(format!("задание с id {} не найдено", quest_id)))?;

    Ok(quest)
}

/// Получение награды за завершение задания — только при выполненном условии и без повторов.
pub async fn claim_quest_reward(
    state: &AppState,
    user_id: Uuid,
    quest_id: Uuid,
) -> Result<QuestReward, AppError> {
    let mut tx = state.db.begin().await.map_err(|e| AppError::Database(e))?;

    let quest: Option<(i64, i64, Option<Uuid>, Option<String>, i64)> = sqlx::query_as(
        "SELECT reward_cr, reward_xp, reward_item_id, stat_key, target_value FROM quests WHERE id = $1 AND is_active = true",
    )
    .bind(quest_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| AppError::Database(e))?;

    let (reward_cr, reward_xp, reward_item_id, stat_key, target_value) = match quest {
        Some(q) => q,
        None => {
            tx.rollback().await.map_err(|e| AppError::Database(e))?;
            return Err(AppError::NotFound(format!(
                "активное задание с id {} не найдено",
                quest_id
            )));
        }
    };

    // Анти-повтор: награда за задание выдаётся один раз
    let already: Option<(Uuid,)> =
        sqlx::query_as("SELECT quest_id FROM user_quests WHERE user_id = $1 AND quest_id = $2")
            .bind(user_id)
            .bind(quest_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|e| AppError::Database(e))?;
    if already.is_some() {
        tx.rollback().await.map_err(|e| AppError::Database(e))?;
        return Err(AppError::BadRequest(
            "награда за задание уже получена".to_string(),
        ));
    }

    // Проверка выполнения по счётчику действий
    if let Some(key) = &stat_key {
        let progress: i64 =
            sqlx::query_scalar("SELECT COALESCE(value, 0) FROM user_stats WHERE user_id = $1 AND key = $2")
                .bind(user_id)
                .bind(key)
                .fetch_optional(&mut *tx)
                .await
                .map_err(|e| AppError::Database(e))?
                .unwrap_or(0);
        if progress < target_value {
            tx.rollback().await.map_err(|e| AppError::Database(e))?;
            return Err(AppError::BadRequest(format!(
                "задание не выполнено: {} / {} — награда появится, когда выполните условие",
                progress, target_value
            )));
        }
    }

    // Фиксируем получение (загон в гонку: ON CONFLICT DO NOTHING)
    let marked = sqlx::query(
        "INSERT INTO user_quests (user_id, quest_id) VALUES ($1, $2) ON CONFLICT (user_id, quest_id) DO NOTHING",
    )
    .bind(user_id)
    .bind(quest_id)
    .execute(&mut *tx)
    .await
    .map_err(|e| AppError::Database(e))?;
    if marked.rows_affected() == 0 {
        tx.rollback().await.map_err(|e| AppError::Database(e))?;
        return Err(AppError::BadRequest(
            "награда за задание уже получена".to_string(),
        ));
    }

    // Начисляем CR внутри этой же транзакции
    if reward_cr > 0 {
        crate::services::balances::credit_in_tx(
            &mut tx,
            crate::services::balances::CreditRequest {
                user_id,
                amount: reward_cr,
                description: format!("награда за задание {}", quest_id),
                idempotency_key: Some(Uuid::new_v4()),
                reference_type: Some("quest_reward".to_string()),
                reference_id: Some(quest_id),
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

    // Начисляем предмет-награду внутри этой же транзакции
    if let Some(item_id) = reward_item_id {
        sqlx::query(
            "INSERT INTO item_instances (id, item_id, owner_id, condition, acquired_from) \
             VALUES ($1, $2, $3, 'mint', 'quest_reward')",
        )
        .bind(Uuid::new_v4())
        .bind(item_id)
        .bind(user_id)
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)?;
    }

    tx.commit().await.map_err(|e| AppError::Database(e))?;

    info!(
        "награда за задание {} получена пользователем {}",
        quest_id, user_id
    );

    Ok(QuestReward {
        cr: reward_cr,
        xp: reward_xp,
        item_id: reward_item_id,
    })
}

// ---------- HTTP-обработчики ----------

use axum::extract::{Path, State};

/// HTTP-запрос на получение награды за задание (user_id игнорируется — личность из сессии).
#[derive(Debug, serde::Deserialize)]
pub struct ClaimQuestRewardHttpRequest {}

/// Обработчик GET /quests — с сессией отдаёт прогресс, без неё — просто список.
pub async fn list_active_quests_handler(
    State(state): State<crate::AppState>,
    headers: axum::http::HeaderMap,
) -> Result<axum::Json<serde_json::Value>, crate::errors::AppError> {
    match crate::auth::user_from_header(&state, &headers).await {
        Ok(user_id) => {
            let quests = list_active_quests_with_progress(&state, user_id).await?;
            Ok(axum::Json(serde_json::to_value(quests).unwrap_or_default()))
        }
        Err(_) => {
            let quests = list_active_quests(&state).await?;
            Ok(axum::Json(serde_json::to_value(quests).unwrap_or_default()))
        }
    }
}

/// Обработчик GET /quests/:id.
pub async fn get_quest_handler(
    State(state): State<crate::AppState>,
    Path(quest_id): Path<Uuid>,
) -> Result<axum::Json<Quest>, crate::errors::AppError> {
    let quest = get_quest(&state, quest_id).await?;
    Ok(axum::Json(quest))
}

/// Обработчик POST /quests/:id/claim.
pub async fn claim_quest_reward_handler(
    State(state): State<crate::AppState>,
    headers: axum::http::HeaderMap,
    Path(quest_id): Path<Uuid>,
) -> Result<axum::Json<QuestReward>, crate::errors::AppError> {
    // Награду получает только владелец задания — из подписанной сессии.
    let user_id = crate::auth::user_from_header(&state, &headers).await?;
    let reward = claim_quest_reward(&state, user_id, quest_id).await?;
    Ok(axum::Json(reward))
}

/// Награда за задание.
#[derive(Debug, Serialize)]
pub struct QuestReward {
    pub cr: i64,
    pub xp: i64,
    pub item_id: Option<Uuid>,
}
