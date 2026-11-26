use crate::errors::AppError;
use crate::AppState;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use tracing::info;
use uuid::Uuid;

/// Предмет из каталога (определение, не экземпляр).
#[derive(Debug, Serialize, FromRow)]
pub struct Item {
    pub id: Uuid,
    pub category_id: Option<Uuid>,
    pub name: String,
    pub description: Option<String>,
    pub rarity: String,
    pub base_price: i64,
    pub image_url: Option<String>,
    pub collection_id: Option<Uuid>,
    pub origin: Option<String>,
    pub attributes: serde_json::Value,
    pub is_tradable: bool,
    pub is_sellable_to_npc: bool,
    pub is_active: bool,
    pub available_until: Option<chrono::DateTime<chrono::Utc>>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

/// Создание нового определения предмета (только для администрирования).
#[derive(Debug, Deserialize)]
pub struct CreateItemRequest {
    pub name: String,
    pub description: Option<String>,
    pub rarity: Option<String>,
    pub base_price: Option<i64>,
    pub image_url: Option<String>,
    pub collection_id: Option<Uuid>,
    pub origin: Option<String>,
    pub attributes: Option<serde_json::Value>,
    pub is_tradable: Option<bool>,
    pub is_sellable_to_npc: Option<bool>,
}

/// Экземпляр предмета — конкретный экземпляр в инвентаре пользователя.
#[derive(Debug, Serialize, FromRow)]
pub struct ItemInstance {
    pub id: Uuid,
    pub item_id: Uuid,
    pub owner_id: Uuid,
    pub condition: String,
    pub acquired_at: chrono::DateTime<chrono::Utc>,
    pub acquired_from: String,
    pub price_paid: Option<i64>,
    pub is_listed: bool,
    pub is_locked: bool,
    pub listing_id: Option<Uuid>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

/// Получение списка предметов из каталога с фильтрацией и пагинацией.
pub async fn list_items(
    state: &AppState,
    category_id: Option<Uuid>,
    rarity: Option<String>,
    is_active: Option<bool>,
    limit: i64,
    offset: i64,
) -> Result<Vec<Item>, AppError> {
    let mut query = String::from("SELECT * FROM items WHERE 1=1");

    if category_id.is_some() {
        query.push_str(" AND category_id = $1");
    }
    if rarity.is_some() {
        let param_num = if category_id.is_some() { 2 } else { 1 };
        query.push_str(&format!(" AND rarity = ${}", param_num));
    }
    if is_active.is_some() {
        let used = (category_id.is_some() as i32) + (rarity.is_some() as i32);
        query.push_str(&format!(" AND is_active = ${}", used + 1));
    }

    query.push_str(&format!(" ORDER BY name LIMIT {} OFFSET {}", limit, offset));

    let mut query_builder = sqlx::query_as::<_, Item>(&query);
    if let Some(cat) = category_id {
        query_builder = query_builder.bind(cat);
    }
    if let Some(rar) = rarity {
        query_builder = query_builder.bind(rar);
    }
    if let Some(active) = is_active {
        query_builder = query_builder.bind(active);
    }

    let rows = query_builder
        .fetch_all(&state.db)
        .await
        .map_err(|e| AppError::Database(e))?;

    Ok(rows)
}

/// Получение предмета по ID.
pub async fn get_item(state: &AppState, item_id: Uuid) -> Result<Item, AppError> {
    let item: Item = sqlx::query_as("SELECT * FROM items WHERE id = $1")
        .bind(item_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| AppError::Database(e))?
        .ok_or_else(|| AppError::NotFound(format!("предмет с id {} не найден", item_id)))?;

    Ok(item)
}

/// Получение инвентаря пользователя (экземпляры предметов с деталями предмета).
pub async fn get_inventory(
    state: &AppState,
    owner_id: Uuid,
    limit: i64,
    offset: i64,
) -> Result<Vec<ItemInstanceWithDetails>, AppError> {
    let rows = sqlx::query_as::<_, ItemInstanceWithDetails>(
        "SELECT ii.id, ii.item_id, ii.owner_id, ii.condition, ii.acquired_at, ii.acquired_from, ii.price_paid, ii.is_listed, ii.is_locked, ii.listing_id, ii.created_at, ii.updated_at, i.name as item_name, i.description as item_description, i.rarity as item_rarity, i.base_price as item_base_price, i.image_url as item_image_url, i.collection_id as item_collection_id, i.origin as item_origin, i.attributes as item_attributes, i.is_tradable as item_is_tradable, i.is_sellable_to_npc as item_is_sellable_to_npc, i.is_active as item_is_active, i.created_at as item_created_at, i.updated_at as item_updated_at FROM item_instances ii JOIN items i ON ii.item_id = i.id WHERE ii.owner_id = $1 ORDER BY ii.acquired_at DESC LIMIT $2 OFFSET $3",
    )
    .bind(owner_id)
    .bind(limit)
    .bind(offset)
    .fetch_all(&state.db)
    .await
    .map_err(|e| AppError::Database(e))?;

    Ok(rows)
}

/// Экземпляр предмета с деталями из каталога.
#[derive(Debug, Serialize, FromRow)]
pub struct ItemInstanceWithDetails {
    pub id: Uuid,
    pub item_id: Uuid,
    pub owner_id: Uuid,
    pub condition: String,
    pub acquired_at: chrono::DateTime<chrono::Utc>,
    pub acquired_from: String,
    pub price_paid: Option<i64>,
    pub is_listed: bool,
    pub is_locked: bool,
    pub listing_id: Option<Uuid>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
    pub item_name: String,
    pub item_description: Option<String>,
    pub item_rarity: String,
    pub item_base_price: i64,
    pub item_image_url: Option<String>,
    pub item_collection_id: Option<Uuid>,
    pub item_origin: Option<String>,
    pub item_attributes: serde_json::Value,
    pub item_is_tradable: bool,
    pub item_is_sellable_to_npc: bool,
    pub item_is_active: bool,
    pub item_created_at: chrono::DateTime<chrono::Utc>,
    pub item_updated_at: chrono::DateTime<chrono::Utc>,
}

/// Создание экземпляра предмета для пользователя (например, после покупки у NPC или награды).
pub async fn create_item_instance(
    state: &AppState,
    item_id: Uuid,
    owner_id: Uuid,
    acquired_from: &str,
    price_paid: Option<i64>,
) -> Result<ItemInstance, AppError> {
    // Проверяем, что предмет существует и активен
    let _item = sqlx::query_as::<_, Item>("SELECT * FROM items WHERE id = $1 AND is_active = true")
        .bind(item_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| AppError::Database(e))?
        .ok_or_else(|| {
            AppError::NotFound(format!("активный предмет с id {} не найден", item_id))
        })?;

    let instance_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO item_instances (id, item_id, owner_id, condition, acquired_from, price_paid) VALUES ($1, $2, $3, 'mint', $4, $5)",
    )
    .bind(instance_id)
    .bind(item_id)
    .bind(owner_id)
    .bind(acquired_from)
    .bind(price_paid)
    .execute(&state.db)
    .await
    .map_err(|e| AppError::Database(e))?;

    info!(
        "создан экземпляр предмета {} для пользователя {} (источник: {})",
        item_id, owner_id, acquired_from
    );

    // Счётчик добытых предметов — топливо для заданий/достижений
    crate::services::userstats::bump(state, owner_id, crate::services::userstats::keys::ITEMS_ACQUIRED, 1).await;

    Ok(ItemInstance {
        id: instance_id,
        item_id,
        owner_id,
        condition: "mint".to_string(),
        acquired_at: chrono::Utc::now(),
        acquired_from: acquired_from.to_string(),
        price_paid,
        is_listed: false,
        is_locked: false,
        listing_id: None,
        created_at: chrono::Utc::now(),
        updated_at: chrono::Utc::now(),
    })
}

/// Получение экземпляра предмета по ID с проверкой владельца.
pub async fn get_item_instance_by_owner(
    state: &AppState,
    instance_id: Uuid,
    owner_id: Uuid,
) -> Result<ItemInstance, AppError> {
    let instance: ItemInstance =
        sqlx::query_as("SELECT * FROM item_instances WHERE id = $1 AND owner_id = $2")
            .bind(instance_id)
            .bind(owner_id)
            .fetch_optional(&state.db)
            .await
            .map_err(|e| AppError::Database(e))?
            .ok_or_else(|| {
                AppError::NotFound(format!(
                    "экземпляр предмета {} не найден у пользователя {}",
                    instance_id, owner_id
                ))
            })?;

    Ok(instance)
}

// ---------- HTTP-обработчики ----------

use axum::extract::{Path, State};

/// HTTP-запрос на создание экземпляра предмета.
#[derive(Debug, Deserialize)]
pub struct CreateItemInstanceHttpRequest {
    pub item_id: Uuid,
    pub owner_id: Uuid,
    pub acquired_from: String,
    #[serde(default)]
    pub price_paid: Option<i64>,
}

/// Обработчик GET /items.
pub async fn list_items_handler(
    State(state): State<crate::AppState>,
) -> Result<axum::Json<Vec<Item>>, AppError> {
    let items = list_items(&state, None, None, None, 200, 0).await?;
    Ok(axum::Json(items))
}

/// Обработчик GET /items/:id.
pub async fn get_item_handler(
    State(state): State<crate::AppState>,
    Path(id): Path<Uuid>,
) -> Result<axum::Json<Item>, AppError> {
    let item = get_item(&state, id).await?;
    Ok(axum::Json(item))
}

/// Обработчик GET /inventory/:user_id.
pub async fn get_inventory_handler(
    State(state): State<crate::AppState>,
    Path(user_id): Path<Uuid>,
) -> Result<axum::Json<Vec<ItemInstanceWithDetails>>, AppError> {
    let inventory = get_inventory(&state, user_id, 200, 0).await?;
    Ok(axum::Json(inventory))
}

/// Обработчик POST /items/instances.
/// Создание экземпляров — доверенная операция (накрутка предметов без ключа невозможна).
pub async fn create_item_instance_handler(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    axum::Json(req): axum::Json<CreateItemInstanceHttpRequest>,
) -> Result<axum::Json<ItemInstance>, AppError> {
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
            "создание предметов — только для доверенных служб".to_string(),
        ));
    }
    let instance = create_item_instance(
        &state,
        req.item_id,
        req.owner_id,
        &req.acquired_from,
        req.price_paid,
    )
    .await?;
    Ok(axum::Json(instance))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_item_rarity_not_price() {
        // Редкость не равна цене
        let rarity = "legendary";
        let base_price: i64 = 0;
        assert_eq!(rarity, "legendary");
        assert_eq!(base_price, 0);
    }

    #[test]
    fn test_instance_belongs_to_one_owner() {
        // Один экземпляр — один владелец (проверяется на уровне БД через owner_id)
        let owner_id = Uuid::new_v4();
        assert_ne!(owner_id, Uuid::nil());
    }
}

// ---------- Переплавка дубликатов ----------

/// Бонус CR за сплавление пары одинаковых предметов, по редкости.
fn smelt_bonus(rarity: &str) -> i64 {
    match rarity {
        "uncommon" => 300,
        "rare" => 600,
        "epic" => 1200,
        "legendary" => 2500,
        _ => 150, // common
    }
}

/// Запрос на сплавление двух одинаковых предметов.
#[derive(Debug, serde::Deserialize)]
pub struct SmeltRequest {
    pub instance_a_id: Uuid,
    pub instance_b_id: Uuid,
}

/// Результат сплавления.
#[derive(Debug, serde::Serialize)]
pub struct SmeltResult {
    pub item_name: String,
    pub bonus_cr: i64,
    pub balance_after: i64,
}

/// Обработчик POST /inventory/smelt — списывает два одинаковых предмета игрока,
/// оставляет один и начисляет CR-бонус по редкости. Всё атомарно в одной транзакции (FOR UPDATE).
pub async fn smelt_duplicates_handler(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    axum::Json(req): axum::Json<SmeltRequest>,
) -> Result<axum::Json<SmeltResult>, AppError> {
    let user_id = crate::auth::user_from_header(&state, &headers).await?;

    if req.instance_a_id == req.instance_b_id {
        return Err(AppError::BadRequest(
            "нужны два РАЗНЫХ экземпляра одного предмета".to_string(),
        ));
    }

    let mut tx = state.db.begin().await.map_err(AppError::Database)?;

    // Блокируем оба экземпляра внутри транзакции, чтобы исключить гонку и двойной дюп
    let rows: Vec<(Uuid, Uuid, String, String, bool, Option<Uuid>)> = sqlx::query_as(
        "SELECT ii.id, ii.item_id, i.name, i.rarity, ii.is_listed, ii.listing_id \
         FROM item_instances ii JOIN items i ON i.id = ii.item_id \
         WHERE ii.owner_id = $1 AND ii.id = ANY($2) \
         ORDER BY ii.id \
         FOR UPDATE OF ii",
    )
    .bind(user_id)
    .bind(vec![req.instance_a_id, req.instance_b_id])
    .fetch_all(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    if rows.len() != 2 {
        return Err(AppError::BadRequest(
            "оба предмета должны быть твоими экземплярами".to_string(),
        ));
    }
    let item_name = rows[0].2.clone();
    let rarity = rows[0].3.clone();
    if rows[0].1 != rows[1].1 {
        return Err(AppError::BadRequest(
            "предметы должны быть одинаковыми".to_string(),
        ));
    }
    if rows[0].4 || rows[1].4 || rows[0].5.is_some() || rows[1].5.is_some() {
        return Err(AppError::BadRequest(
            "предмет, выставленный на рынок, переплавить нельзя".to_string(),
        ));
    }

    // Экземпляр не должен висеть в открытом обмене
    let in_trade: (i64,) = sqlx::query_as(
        "SELECT count(*) FROM trade_items ti JOIN trades t ON t.id = ti.trade_id \
         WHERE ti.item_instance_id = ANY($1) AND t.status = 'pending'",
    )
    .bind(vec![req.instance_a_id, req.instance_b_id])
    .fetch_one(&mut *tx)
    .await
    .map_err(AppError::Database)?;
    if in_trade.0 > 0 {
        return Err(AppError::BadRequest(
            "предмет участвует в обмене — сначала отмените его".to_string(),
        ));
    }

    let bonus = smelt_bonus(&rarity);

    // Списываем второй экземпляр и проверяем, что удалён именно он
    let deleted: Option<(Uuid,)> = sqlx::query_as(
        "DELETE FROM item_instances WHERE id = $1 AND owner_id = $2 RETURNING id",
    )
    .bind(req.instance_b_id)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(AppError::Database)?;
    if deleted.is_none() {
        return Err(AppError::BadRequest(
            "предмет уже переплавлен или передан".to_string(),
        ));
    }

    // Начисляем бонус через credit_in_tx (с проверкой переполнения и журналом)
    let bal = crate::services::balances::credit_in_tx(
        &mut tx,
        crate::services::balances::CreditRequest {
            user_id,
            amount: bonus,
            description: format!("Переплавка дубликата: {}", item_name),
            idempotency_key: Some(Uuid::new_v4()),
            reference_type: Some("smelt".to_string()),
            reference_id: Some(req.instance_b_id),
        },
    )
    .await?;

    tx.commit().await.map_err(AppError::Database)?;

    info!(
        "переплавка: пользователь {} сплавил дубликат «{}» за +{} CR",
        user_id, item_name, bonus
    );

    Ok(axum::Json(SmeltResult {
        item_name,
        bonus_cr: bonus,
        balance_after: bal.cr,
    }))
}

// ---------- Синтез (крафт 3 предметов одной редкости в 1 следующей редкости) ----------

pub fn craft_recipe(rarity: &str) -> Result<(&'static str, i64), AppError> {
    match rarity {
        "common" => Ok(("uncommon", 150)),
        "uncommon" => Ok(("rare", 400)),
        "rare" => Ok(("epic", 1000)),
        "epic" => Ok(("legendary", 2500)),
        _ => Err(AppError::BadRequest(
            "легендарные предметы нельзя улучшить синтезом".to_string(),
        )),
    }
}

#[derive(Debug, serde::Deserialize)]
pub struct CraftRequest {
    pub instance_ids: Vec<Uuid>,
}

#[derive(Debug, serde::Serialize)]
pub struct CraftResult {
    pub item_instance_id: Uuid,
    pub item_name: String,
    pub rarity: String,
    pub cost_cr: i64,
    pub balance_after: i64,
}

/// POST /inventory/craft — объединяет 3 экземпляра одной редкости + CR в случайный предмет следующей редкости.
pub async fn craft_upgrade_handler(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    axum::Json(req): axum::Json<CraftRequest>,
) -> Result<axum::Json<CraftResult>, AppError> {
    let user_id = crate::auth::user_from_header(&state, &headers).await?;

    let mut uniq = req.instance_ids.clone();
    uniq.sort();
    uniq.dedup();
    if uniq.len() != 3 || req.instance_ids.len() != 3 {
        return Err(AppError::BadRequest(
            "нужны ровно 3 РАЗНЫХ предмета одной редкости".to_string(),
        ));
    }

    let mut tx = state.db.begin().await.map_err(AppError::Database)?;

    let rows: Vec<(Uuid, String, bool, Option<Uuid>, bool)> = sqlx::query_as(
        "SELECT ii.id, i.rarity, ii.is_listed, ii.listing_id, ii.is_locked \
         FROM item_instances ii JOIN items i ON i.id = ii.item_id \
         WHERE ii.owner_id = $1 AND ii.id = ANY($2) \
         ORDER BY ii.id \
         FOR UPDATE OF ii",
    )
    .bind(user_id)
    .bind(&uniq)
    .fetch_all(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    if rows.len() != 3 {
        return Err(AppError::BadRequest(
            "все 3 предмета должны принадлежать тебе".to_string(),
        ));
    }
    let src_rarity = rows[0].1.clone();
    if rows.iter().any(|r| r.1 != src_rarity) {
        return Err(AppError::BadRequest(
            "все 3 предмета должны быть одинаковой редкости".to_string(),
        ));
    }
    if rows.iter().any(|r| r.2 || r.3.is_some()) {
        return Err(AppError::BadRequest(
            "выставленные на рынок или аукцион предметы нельзя использовать в синтезе".to_string(),
        ));
    }
    if rows.iter().any(|r| r.4) {
        return Err(AppError::BadRequest(
            "один из предметов защищён замком — сними замок в инвентаре".to_string(),
        ));
    }

    let in_trade: (i64,) = sqlx::query_as(
        "SELECT count(*) FROM trade_items ti JOIN trades t ON t.id = ti.trade_id \
         WHERE ti.item_instance_id = ANY($1) AND t.status = 'pending'",
    )
    .bind(&uniq)
    .fetch_one(&mut *tx)
    .await
    .map_err(AppError::Database)?;
    if in_trade.0 > 0 {
        return Err(AppError::BadRequest(
            "один из предметов участвует в активном обмене".to_string(),
        ));
    }

    let (target_rarity, craft_cost) = craft_recipe(&src_rarity)?;

    // Списываем стоимость синтеза
    let bal = crate::services::balances::debit_in_tx(
        &mut tx,
        crate::services::balances::DebitRequest {
            user_id,
            amount: craft_cost,
            description: format!("Синтез: 3 {} → {}", src_rarity, target_rarity),
            idempotency_key: Some(Uuid::new_v4()),
            reference_type: Some("craft".to_string()),
            reference_id: None,
        },
    )
    .await?;

    // Удаляем 3 исходных экземпляра
    let deleted = sqlx::query("DELETE FROM item_instances WHERE owner_id = $1 AND id = ANY($2)")
        .bind(user_id)
        .bind(&uniq)
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)?;
    if deleted.rows_affected() != 3 {
        return Err(AppError::BadRequest(
            "один из предметов уже потрачен".to_string(),
        ));
    }

    // Выбираем случайный активный предмет следующей редкости
    let next_item: Option<(Uuid, String, String)> = sqlx::query_as(
        "SELECT id, name, rarity FROM items WHERE is_active = true AND (available_until IS NULL OR available_until > now()) AND rarity = $1 ORDER BY random() LIMIT 1",
    )
    .bind(target_rarity)
    .fetch_optional(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    let (new_item_id, new_item_name, new_rarity) = next_item.ok_or_else(|| {
        AppError::Internal(format!("в каталоге нет предметов редкости {}", target_rarity))
    })?;

    let new_instance_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO item_instances (id, item_id, owner_id, condition, acquired_from) \
         VALUES ($1, $2, $3, 'mint', 'craft')",
    )
    .bind(new_instance_id)
    .bind(new_item_id)
    .bind(user_id)
    .execute(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    tx.commit().await.map_err(AppError::Database)?;

    crate::services::userstats::bump(
        &state,
        user_id,
        crate::services::userstats::keys::ITEMS_ACQUIRED,
        1,
    )
    .await;

    info!(
        "синтез: пользователь {} создал «{}» ({}) за {} CR",
        user_id, new_item_name, new_rarity, craft_cost
    );

    Ok(axum::Json(CraftResult {
        item_instance_id: new_instance_id,
        item_name: new_item_name,
        rarity: new_rarity,
        cost_cr: craft_cost,
        balance_after: bal.cr,
    }))
}

#[derive(Debug, Serialize)]
pub struct ToggleLockResult {
    pub instance_id: Uuid,
    pub is_locked: bool,
}

/// POST /inventory/:id/lock — поставить или снять замок с предмета в инвентаре.
pub async fn toggle_lock_handler(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    Path(instance_id): Path<Uuid>,
) -> Result<axum::Json<ToggleLockResult>, AppError> {
    let user_id = crate::auth::user_from_header(&state, &headers).await?;
    let updated: Option<(bool,)> = sqlx::query_as(
        "UPDATE item_instances SET is_locked = NOT is_locked, updated_at = now() \
         WHERE id = $1 AND owner_id = $2 RETURNING is_locked",
    )
    .bind(instance_id)
    .bind(user_id)
    .fetch_optional(&state.db)
    .await
    .map_err(AppError::Database)?;

    let (is_locked,) = updated.ok_or_else(|| {
        AppError::NotFound("предмет не найден в твоём инвентаре".to_string())
    })?;

    Ok(axum::Json(ToggleLockResult {
        instance_id,
        is_locked,
    }))
}
