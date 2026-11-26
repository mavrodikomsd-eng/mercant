use crate::errors::AppError;
use crate::AppState;
use serde::Serialize;
use sqlx::FromRow;
use tracing::info;
use chrono::Datelike;
use uuid::Uuid;

/// Предмет NPC-магазина с ценой.
#[derive(Debug, Serialize, FromRow)]
pub struct NpcShopItem {
    pub item_id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub rarity: String,
    pub price_cr: i64,
    pub image_url: Option<String>,
    pub stock: Option<i32>, // NULL = неограниченно
    /// Ежедневный множитель скупщика (детерминированный от даты и предмета).
    #[sqlx(skip)]
    pub npc_sell_mult: f64,
    /// Сколько скупщик заплатит сегодня: base_price × 0.5 × множитель.
    #[sqlx(skip)]
    pub npc_sell_price: i64,
}

/// Ежедневный «спрос» скупщика: даже в пик спроса цена скупки заметно ниже магазинной,
/// чтобы исключить перепродажу «купил у NPC -> сдал скупщику».
/// Распределение: 6% ×1.8 (54% базы), 14% ×1.4 (42%), 40% ×1.0 (30%), 40% ×0.6 (18%).
pub fn npc_sell_multiplier(day: i64, item_id: Uuid) -> f64 {
    let mut h: u64 = 0x9E37_79B9_7F4A_7C15u64 ^ (day as u64).wrapping_mul(0xBF58_47D3_6CCE_5315);
    for b in item_id.as_bytes() {
        h = h.rotate_left(7) ^ (*b as u64);
    }
    let x = (h ^ (h >> 29)) % 100;
    if x < 6 {
        1.8
    } else if x < 20 {
        1.4
    } else if x < 60 {
        1.0
    } else {
        0.6
    }
}

pub fn npc_sell_price_for(base_price: i64, mult: f64) -> i64 {
    let max_cap = ((base_price as f64) * 0.60).floor() as i64;
    let p = ((base_price as f64) * 0.30 * mult).round() as i64;
    p.min(max_cap.max(1)).max(1)
}

/// NPC-магазин: список предметов на продажу.
pub async fn list_npc_shop(state: &AppState) -> Result<Vec<NpcShopItem>, AppError> {
    // Временно: возвращаем все активные предметы с базовой ценой как ценой NPC
    // В будущем здесь будет отдельная таблица npc_shop_items с ценами и остатками
    let rows = sqlx::query_as::<_, NpcShopItem>(
        "SELECT i.id as item_id, i.name, i.description, i.rarity, i.base_price as price_cr, i.image_url, NULL as stock FROM items i WHERE i.is_active = true AND i.is_sellable_to_npc = true ORDER BY i.name",
    )
    .fetch_all(&state.db)
    .await
    .map_err(|e| AppError::Database(e))?;

    let day = chrono::Utc::now().num_days_from_ce() as i64;
    let mut out = Vec::with_capacity(rows.len());
    for mut it in rows {
        it.npc_sell_mult = npc_sell_multiplier(day, it.item_id);
        it.npc_sell_price = npc_sell_price_for(it.price_cr, it.npc_sell_mult);
        out.push(it);
    }
    Ok(out)
}

/// Покупка предмета у NPC.
/// Атомарно в одной транзакции: списывает CR у пользователя, создаёт экземпляр предмета.
pub async fn buy_from_npc(
    state: &AppState,
    user_id: Uuid,
    item_id: Uuid,
) -> Result<NpcPurchaseResult, AppError> {
    let mut tx = state.db.begin().await.map_err(AppError::Database)?;

    // Получаем предмет и его цену
    let item: Option<(String, i64)> = sqlx::query_as(
        "SELECT i.name, i.base_price FROM items i WHERE i.id = $1 AND i.is_active = true AND i.is_sellable_to_npc = true",
    )
    .bind(item_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    let (item_name, price_cr) = match item {
        Some((name, price)) => (name, price),
        None => {
            return Err(AppError::NotFound(format!(
                "предмет {} не найден в NPC-магазине",
                item_id
            )));
        }
    };

    if price_cr <= 0 {
        return Err(AppError::BadRequest(
            "предмет недоступен для покупки".to_string(),
        ));
    }

    // Списываем CR внутри этой же транзакции
    use crate::services::balances::{debit_in_tx, DebitRequest};
    let balance_after = debit_in_tx(
        &mut tx,
        DebitRequest {
            user_id,
            amount: price_cr,
            description: format!("покупка у NPC: {}", item_name),
            idempotency_key: Some(Uuid::new_v4()),
            reference_type: Some("npc_purchase".to_string()),
            reference_id: Some(item_id),
        },
    )
    .await?;

    // Создаём экземпляр предмета внутри этой же транзакции
    let instance_id = Uuid::new_v4();
    let instance = sqlx::query_as::<_, crate::services::items::ItemInstance>(
        "INSERT INTO item_instances (id, item_id, owner_id, condition, acquired_from, price_paid) \
         VALUES ($1, $2, $3, 'mint', 'npc_shop', $4) \
         RETURNING *",
    )
    .bind(instance_id)
    .bind(item_id)
    .bind(user_id)
    .bind(price_cr)
    .fetch_one(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    tx.commit().await.map_err(AppError::Database)?;

    crate::services::userstats::bump(
        state,
        user_id,
        crate::services::userstats::keys::ITEMS_ACQUIRED,
        1,
    )
    .await;

    info!(
        "пользователь {} купил у NPC предмет {} за {} CR",
        user_id, item_name, price_cr
    );

    Ok(NpcPurchaseResult {
        item_instance: instance,
        price_cr,
        balance_after_cr: balance_after.cr,
    })
}

/// Результат покупки у NPC.
#[derive(Debug, Serialize)]
pub struct NpcPurchaseResult {
    pub item_instance: crate::services::items::ItemInstance,
    pub price_cr: i64,
    pub balance_after_cr: i64,
}

/// Продажа предмета NPC-скупщику.
/// Атомарно в одной транзакции (FOR UPDATE + RETURNING + credit_in_tx): защищено от двойной продажи и гонок.
pub async fn sell_to_npc(
    state: &AppState,
    user_id: Uuid,
    instance_id: Uuid,
) -> Result<NpcSaleResult, AppError> {
    let mut tx = state.db.begin().await.map_err(AppError::Database)?;

    // Блокируем строку экземпляра предмета, чтобы параллельный запрос не смог продать его повторно
    let instance: Option<(Uuid, String, i64, bool)> = sqlx::query_as(
        "SELECT ii.item_id, i.name, i.base_price, i.is_sellable_to_npc \
         FROM item_instances ii JOIN items i ON ii.item_id = i.id \
         WHERE ii.id = $1 AND ii.owner_id = $2 AND ii.is_listed = false AND ii.is_locked = false AND ii.listing_id IS NULL \
         FOR UPDATE OF ii",
    )
    .bind(instance_id)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    let (item_id, item_name, base_price, is_sellable) = match instance {
        Some((item_id, name, price, sellable)) => (item_id, name, price, sellable),
        None => {
            return Err(AppError::NotFound(format!(
                "экземпляр предмета {} не найден у пользователя {} или недоступен для продажи",
                instance_id, user_id
            )));
        }
    };

    if !is_sellable {
        return Err(AppError::BadRequest(format!(
            "предмет {} не может быть продан NPC",
            item_name
        )));
    }

    // Проверяем, что предмет не участвует в открытом обмене
    let in_trade: (i64,) = sqlx::query_as(
        "SELECT count(*) FROM trade_items ti JOIN trades t ON t.id = ti.trade_id \
         WHERE ti.item_instance_id = $1 AND t.status = 'pending'",
    )
    .bind(instance_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(AppError::Database)?;
    if in_trade.0 > 0 {
        return Err(AppError::BadRequest(
            "предмет участвует в активном обмене — сначала отклоните или отмените обмен".to_string(),
        ));
    }

    let mult = npc_sell_multiplier(chrono::Utc::now().num_days_from_ce() as i64, item_id);
    let sell_price = npc_sell_price_for(base_price, mult);

    // Удаляем экземпляр и убеждаемся, что удалена ровно 1 строка
    let deleted: Option<(Uuid,)> = sqlx::query_as(
        "DELETE FROM item_instances WHERE id = $1 AND owner_id = $2 RETURNING id",
    )
    .bind(instance_id)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(AppError::Database)?;
    if deleted.is_none() {
        return Err(AppError::BadRequest(
            "предмет уже продан или передан".to_string(),
        ));
    }

    // Начисляем CR внутри этой же транзакции
    use crate::services::balances::credit_in_tx;
    let balance_after = credit_in_tx(
        &mut tx,
        crate::services::balances::CreditRequest {
            user_id,
            amount: sell_price,
            description: format!("продажа NPC: {}", item_name),
            idempotency_key: Some(Uuid::new_v4()),
            reference_type: Some("npc_sale".to_string()),
            reference_id: Some(instance_id),
        },
    )
    .await?;

    tx.commit().await.map_err(AppError::Database)?;

    info!(
        "пользователь {} продал NPC предмет {} за {} CR",
        user_id, item_name, sell_price
    );

    Ok(NpcSaleResult {
        item_id,
        item_name,
        sell_price_cr: sell_price,
        balance_after_cr: balance_after.cr,
    })
}

// ---------- HTTP-обработчики ----------

use axum::extract::State;

/// HTTP-запрос на покупку у NPC.
#[derive(Debug, serde::Deserialize)]
pub struct NpcBuyHttpRequest {
    pub user_id: Uuid,
    pub item_id: Uuid,
}

/// HTTP-запрос на продажу NPC.
#[derive(Debug, serde::Deserialize)]
pub struct NpcSellHttpRequest {
    pub user_id: Uuid,
    pub instance_id: Uuid,
}

/// Обработчик GET /npc/shop.
pub async fn list_npc_shop_handler(
    State(state): State<crate::AppState>,
) -> Result<axum::Json<Vec<NpcShopItem>>, crate::errors::AppError> {
    let items = list_npc_shop(&state).await?;
    Ok(axum::Json(items))
}

/// Обработчик POST /npc/buy.
pub async fn buy_from_npc_handler(
    State(state): State<crate::AppState>,
    headers: axum::http::HeaderMap,
    axum::Json(req): axum::Json<NpcBuyHttpRequest>,
) -> Result<axum::Json<NpcPurchaseResult>, crate::errors::AppError> {
    // Личность покупателя — из подписанной сессии; user_id из тела игнорируется.
    let user_id = crate::auth::user_from_header(&state, &headers).await?;
    let result = buy_from_npc(&state, user_id, req.item_id).await?;
    crate::services::userstats::bump(&state, user_id, crate::services::userstats::keys::NPC_PURCHASES, 1).await;
    Ok(axum::Json(result))
}

/// Обработчик POST /npc/sell.
pub async fn sell_to_npc_handler(
    State(state): State<crate::AppState>,
    headers: axum::http::HeaderMap,
    axum::Json(req): axum::Json<NpcSellHttpRequest>,
) -> Result<axum::Json<NpcSaleResult>, crate::errors::AppError> {
    let user_id = crate::auth::user_from_header(&state, &headers).await?;
    let result = sell_to_npc(&state, user_id, req.instance_id).await?;
    crate::services::userstats::bump(&state, user_id, crate::services::userstats::keys::NPC_SALES, 1).await;
    Ok(axum::Json(result))
}

/// Результат продажи NPC.
#[derive(Debug, Serialize)]
pub struct NpcSaleResult {
    pub item_id: Uuid,
    pub item_name: String,
    pub sell_price_cr: i64,
    pub balance_after_cr: i64,
}
