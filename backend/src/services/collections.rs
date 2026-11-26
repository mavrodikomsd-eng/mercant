use crate::errors::AppError;
use crate::AppState;
use serde::Serialize;
use sqlx::FromRow;
use tracing::info;
use uuid::Uuid;

/// Коллекция с прогрессом пользователя.
#[derive(Debug, Serialize, FromRow)]
pub struct CollectionWithProgress {
    pub id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub image_url: Option<String>,
    pub reward_cr: i64,
    pub reward_xp: i64,
    pub reward_item_id: Option<Uuid>,
    pub reward_special: Option<String>,
    pub is_permanent: bool,
    pub sort_order: i32,
    pub is_active: bool,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub items_collected: i32,
    pub items_total: i32,
    pub is_completed: bool,
    pub reward_claimed: bool,
}

/// Список коллекций с прогрессом пользователя.
/// Перед чтением пересчитывает прогресс из инвентаря: сколько обязательных
/// предметов каждой коллекции есть у игрока прямо сейчас.
pub async fn list_collections_with_progress(
    state: &AppState,
    user_id: Uuid,
) -> Result<Vec<CollectionWithProgress>, AppError> {
    // Пересчёт прогресса (синхронизация user_collections с фактическим инвентарём).
    sqlx::query(
        "INSERT INTO user_collections (user_id, collection_id, items_collected, items_total, is_completed, completed_at) \
         SELECT $1, c.id, \
                COUNT(DISTINCT ii.item_id) FILTER (WHERE ci.is_required), \
                COUNT(DISTINCT ci.item_id) FILTER (WHERE ci.is_required), \
                COUNT(DISTINCT ii.item_id) FILTER (WHERE ci.is_required) >= COUNT(DISTINCT ci.item_id) FILTER (WHERE ci.is_required) AND COUNT(ci.item_id) FILTER (WHERE ci.is_required) > 0, \
                CASE WHEN COUNT(DISTINCT ii.item_id) FILTER (WHERE ci.is_required) >= COUNT(DISTINCT ci.item_id) FILTER (WHERE ci.is_required) AND COUNT(ci.item_id) FILTER (WHERE ci.is_required) > 0 THEN now() END \
         FROM collections c \
         JOIN collection_items ci ON ci.collection_id = c.id AND ci.is_required = true \
         LEFT JOIN item_instances ii ON ii.item_id = ci.item_id AND ii.owner_id = $1 \
         WHERE c.is_active = true \
         GROUP BY c.id \
         ON CONFLICT (user_id, collection_id) DO UPDATE SET \
             items_collected = EXCLUDED.items_collected, \
             items_total = EXCLUDED.items_total, \
             is_completed = EXCLUDED.is_completed, \
             completed_at = COALESCE(user_collections.completed_at, EXCLUDED.completed_at)",
    )
    .bind(user_id)
    .execute(&state.db)
    .await
    .map_err(AppError::Database)?;

    let rows = sqlx::query_as::<_, CollectionWithProgress>(
        "SELECT c.id, c.name, c.description, c.image_url, c.reward_cr, c.reward_xp, c.reward_item_id, c.reward_special, c.is_permanent, c.sort_order, c.is_active, c.created_at, COALESCE(uc.items_collected, 0) as items_collected, COALESCE(uc.items_total, 0) as items_total, COALESCE(uc.is_completed, false) as is_completed, COALESCE(uc.reward_claimed, false) as reward_claimed FROM collections c LEFT JOIN user_collections uc ON c.id = uc.collection_id AND uc.user_id = $1 WHERE c.is_active = true ORDER BY c.sort_order",
    )
    .bind(user_id)
    .fetch_all(&state.db)
    .await?;

    Ok(rows)
}

/// Получение состава коллекции (какие предметы входят, какие собраны пользователем).
pub async fn get_collection_items(
    state: &AppState,
    collection_id: Uuid,
    user_id: Uuid,
) -> Result<Vec<CollectionItemDetail>, AppError> {
    let rows = sqlx::query_as::<_, CollectionItemDetail>(
        "SELECT ci.item_id, ci.is_required, ci.sort_order, i.name, i.description, i.rarity, i.base_price, i.image_url, ii.id as instance_id, ii.owner_id, ii.condition, ii.acquired_at FROM collection_items ci JOIN items i ON ci.item_id = i.id LEFT JOIN item_instances ii ON ii.item_id = i.id AND ii.owner_id = $1 WHERE ci.collection_id = $1 ORDER BY ci.sort_order",
    )
    .bind(collection_id)
    .bind(user_id)
    .fetch_all(&state.db)
    .await?;

    Ok(rows)
}

/// Деталь предмета в коллекции с признаком собранности.
#[derive(Debug, Serialize, FromRow)]
pub struct CollectionItemDetail {
    pub item_id: Uuid,
    pub is_required: bool,
    pub sort_order: i32,
    pub name: String,
    pub description: Option<String>,
    pub rarity: String,
    pub base_price: i64,
    pub image_url: Option<String>,
    pub instance_id: Option<Uuid>,
    pub owner_id: Option<Uuid>,
    pub condition: Option<String>,
    pub acquired_at: Option<chrono::DateTime<chrono::Utc>>,
}

/// Начисление награды за завершение коллекции.
pub async fn claim_collection_reward(
    state: &AppState,
    user_id: Uuid,
    collection_id: Uuid,
) -> Result<CollectionReward, AppError> {
    let mut tx = state.db.begin().await.map_err(|e| AppError::Database(e))?;

    // Блокируем строку коллекции игрока для предотвращения двойного клейма при гонке
    let progress: Option<(bool, bool, i64, i64, Option<Uuid>, Option<String>,)> = sqlx::query_as(
        "SELECT uc.is_completed, uc.reward_claimed, c.reward_cr, c.reward_xp, c.reward_item_id, c.reward_special FROM user_collections uc JOIN collections c ON uc.collection_id = c.id WHERE uc.user_id = $1 AND uc.collection_id = $2 FOR UPDATE OF uc",
    )
    .bind(user_id)
    .bind(collection_id)
    .fetch_optional(&mut *tx)
    .await?;

    let (is_completed, reward_claimed, reward_cr, reward_xp, reward_item_id, reward_special) =
        match progress {
            Some((completed, claimed, cr, xp, item_id, special)) => {
                (completed, claimed, cr, xp, item_id, special)
            }
            None => {
                return Err(AppError::NotFound(format!(
                    "коллекция {} не найдена у пользователя {}",
                    collection_id, user_id
                )));
            }
        };

    if !is_completed {
        return Err(AppError::BadRequest(
            "коллекция ещё не завершена".to_string(),
        ));
    }

    if reward_claimed {
        return Err(AppError::BadRequest(
            "награда за коллекцию уже получена".to_string(),
        ));
    }

    // Отмечаем награду как полученную сразу под блокировкой
    sqlx::query("UPDATE user_collections SET reward_claimed = true WHERE user_id = $1 AND collection_id = $2")
        .bind(user_id)
        .bind(collection_id)
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)?;

    // Начисляем CR внутри этой же транзакции
    if reward_cr > 0 {
        crate::services::balances::credit_in_tx(
            &mut tx,
            crate::services::balances::CreditRequest {
                user_id,
                amount: reward_cr,
                description: format!("награда за завершение коллекции {}", collection_id),
                idempotency_key: Some(Uuid::new_v4()),
                reference_type: Some("collection_reward".to_string()),
                reference_id: Some(collection_id),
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
             VALUES ($1, $2, $3, 'mint', 'collection_reward')",
        )
        .bind(Uuid::new_v4())
        .bind(item_id)
        .bind(user_id)
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)?;
    }

    tx.commit().await.map_err(AppError::Database)?;

    info!(
        "награда за коллекцию {} получена пользователем {}",
        collection_id, user_id
    );

    Ok(CollectionReward {
        cr: reward_cr,
        xp: reward_xp,
        item_id: reward_item_id,
        special: reward_special,
    })
}

// ---------- HTTP-обработчики ----------

use axum::extract::{Path, State};

/// HTTP-запрос на получение награды за коллекцию.
#[derive(Debug, serde::Deserialize)]
pub struct ClaimCollectionRewardHttpRequest {
    pub user_id: Uuid,
}

/// Обработчик GET /collections.
pub async fn list_collections_with_progress_handler(
    State(state): State<crate::AppState>,
    axum::Json(req): axum::Json<ClaimCollectionRewardHttpRequest>,
) -> Result<axum::Json<Vec<CollectionWithProgress>>, crate::errors::AppError> {
    let collections = list_collections_with_progress(&state, req.user_id).await?;
    Ok(axum::Json(collections))
}

/// Обработчик GET /collections/:id/items.
pub async fn get_collection_items_handler(
    State(state): State<crate::AppState>,
    Path(collection_id): Path<Uuid>,
    axum::Json(req): axum::Json<ClaimCollectionRewardHttpRequest>,
) -> Result<axum::Json<Vec<CollectionItemDetail>>, crate::errors::AppError> {
    let items = get_collection_items(&state, collection_id, req.user_id).await?;
    Ok(axum::Json(items))
}

/// Обработчик POST /collections/:id/claim.
pub async fn claim_collection_reward_handler(
    State(state): State<crate::AppState>,
    headers: axum::http::HeaderMap,
    Path(collection_id): Path<Uuid>,
    axum::Json(req): axum::Json<ClaimCollectionRewardHttpRequest>,
) -> Result<axum::Json<CollectionReward>, crate::errors::AppError> {
    // Награду получает только владелец коллекции — из подписанной сессии.
    let user_id = crate::auth::user_from_header(&state, &headers).await?;
    let reward = claim_collection_reward(&state, user_id, collection_id).await?;
    Ok(axum::Json(reward))
}

/// Награда за коллекцию.
#[derive(Debug, Serialize)]
pub struct CollectionReward {
    pub cr: i64,
    pub xp: i64,
    pub item_id: Option<Uuid>,
    pub special: Option<String>,
}
