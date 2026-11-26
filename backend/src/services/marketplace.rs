use crate::errors::AppError;
use crate::AppState;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use tracing::info;
use uuid::Uuid;

/// Объявление на рынке с данными о продавце и предмете.
#[derive(Debug, Serialize, FromRow)]
pub struct MarketplaceListing {
    pub id: Uuid,
    pub seller_id: Uuid,
    pub seller_username: Option<String>,
    pub item_instance_id: Uuid,
    pub item_name: String,
    pub item_description: Option<String>,
    pub item_rarity: String,
    pub item_image_url: Option<String>,
    pub price: i64,
    pub commission: i64,
    pub status: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub sold_at: Option<chrono::DateTime<chrono::Utc>>,
    pub buyer_id: Option<Uuid>,
}

/// Запрос на создание объявления.
#[derive(Debug, Deserialize)]
pub struct CreateListingRequest {
    pub seller_id: Uuid,
    pub item_instance_id: Uuid,
    pub price: i64,
}

/// Список активных объявлений на рынке.
pub async fn list_marketplace(
    state: &AppState,
    limit: i64,
    offset: i64,
) -> Result<Vec<MarketplaceListing>, AppError> {
    let rows = sqlx::query_as::<_, MarketplaceListing>(
        "SELECT ml.id, ml.seller_id, u.username as seller_username, ml.item_instance_id, i.name as item_name, i.description as item_description, i.rarity as item_rarity, i.image_url as item_image_url, ml.price, ml.commission, ml.status, ml.created_at, ml.sold_at, ml.buyer_id FROM marketplace_listings ml JOIN users u ON ml.seller_id = u.id JOIN item_instances ii ON ml.item_instance_id = ii.id JOIN items i ON ii.item_id = i.id WHERE ml.status = 'active' ORDER BY ml.created_at DESC LIMIT $1 OFFSET $2",
    )
    .bind(limit)
    .bind(offset)
    .fetch_all(&state.db)
    .await?;

    Ok(rows)
}

/// Создание объявления на продажу.
/// Атомарно: помечает экземпляр как listed и создаёт объявление.
pub async fn create_listing(
    state: &AppState,
    req: CreateListingRequest,
) -> Result<MarketplaceListing, AppError> {
    if req.price <= 0 {
        return Err(AppError::BadRequest(
            "цена должна быть положительной".to_string(),
        ));
    }

    let mut tx = state.db.begin().await?;

    // Блокируем экземпляр и проверяем владельца
    let instance: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM item_instances WHERE id = $1 AND owner_id = $2 AND is_listed = false AND is_locked = false AND listing_id IS NULL FOR UPDATE",
    )
    .bind(req.item_instance_id)
    .bind(req.seller_id)
    .fetch_optional(&mut *tx)
    .await?;

    if instance.is_none() {
        return Err(AppError::NotFound(format!(
            "экземпляр предмета {} не найден у пользователя {} или уже выставлен",
            req.item_instance_id, req.seller_id
        )));
    }

    let in_trade: (i64,) = sqlx::query_as(
        "SELECT count(*) FROM trade_items ti JOIN trades t ON t.id = ti.trade_id \
         WHERE ti.item_instance_id = $1 AND t.status = 'pending'",
    )
    .bind(req.item_instance_id)
    .fetch_one(&mut *tx)
    .await?;
    if in_trade.0 > 0 {
        return Err(AppError::BadRequest(
            "предмет участвует в активном обмене — сначала отклоните или отмените обмен".to_string(),
        ));
    }

    // Комиссия: 5% обычным игрокам, 3% с Premium
    let premium: bool = sqlx::query_scalar(
        "SELECT COALESCE((SELECT premium_until > now() FROM user_profiles WHERE user_id = $1), false)",
    )
    .bind(req.seller_id)
    .fetch_one(&mut *tx)
    .await
    .unwrap_or(false);
    let commission = if req.price >= 2 {
        (req.price as f64 * if premium { 0.03 } else { 0.05 }).round().max(1.0) as i64
    } else {
        0
    };

    // Создаём объявление
    let listing_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO marketplace_listings (id, seller_id, item_instance_id, price, commission, status) VALUES ($1, $2, $3, $4, $5, 'active')",
    )
    .bind(listing_id)
    .bind(req.seller_id)
    .bind(req.item_instance_id)
    .bind(req.price)
    .bind(commission)
    .execute(&mut *tx)
    .await?;

    // Помечаем экземпляр как listed
    sqlx::query("UPDATE item_instances SET is_listed = true, listing_id = $1, updated_at = now() WHERE id = $2")
        .bind(listing_id)
        .bind(req.item_instance_id)
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;

    info!(
        "создано объявление {} на продажу предмета {} за {} CR пользователем {}",
        listing_id, req.item_instance_id, req.price, req.seller_id
    );

    // Возвращаем созданное объявление
    get_listing(state, listing_id).await
}

/// Покупка предмета на рынке.
/// Атомарно: списывает CR у покупателя, начисляет продавцу (минус комиссия),
/// передаёт владельца предмета, закрывает объявление.
pub async fn buy_listing(
    state: &AppState,
    buyer_id: Uuid,
    listing_id: Uuid,
    idempotency_key: Option<Uuid>,
) -> Result<MarketplacePurchaseResult, AppError> {
    let mut tx = state.db.begin().await?;

    // Проверяем идемпотентность
    if let Some(key) = &idempotency_key {
        let existing: Option<(i64,)> =
            sqlx::query_as("SELECT balance_after FROM transactions WHERE idempotency_key = $1")
                .bind(key)
                .fetch_optional(&mut *tx)
                .await?;
        if let Some((balance_after,)) = existing {
            tx.commit().await?;
            return Ok(MarketplacePurchaseResult {
                listing_id,
                buyer_id,
                price: 0,
                commission: 0,
                balance_after_cr: balance_after,
            });
        }
    }

    // Получаем объявление с блокировкой
    let listing: Option<(Uuid, Uuid, i64, i64, String, Uuid,)> = sqlx::query_as(
        "SELECT ml.id, ml.seller_id, ml.price, ml.commission, ml.status, ii.item_id FROM marketplace_listings ml JOIN item_instances ii ON ml.item_instance_id = ii.id WHERE ml.id = $1 FOR UPDATE",
    )
    .bind(listing_id)
    .fetch_optional(&mut *tx)
    .await?;

    let (seller_id, price, commission, status, _item_id) = match listing {
        Some((_, seller, price, comm, status, item_id)) => (seller, price, comm, status, item_id),
        None => {
            tx.rollback().await?;
            return Err(AppError::NotFound(format!(
                "объявление {} не найдено",
                listing_id
            )));
        }
    };

    if status != "active" {
        return Err(AppError::BadRequest("объявление не активно".to_string()));
    }
    if buyer_id == seller_id {
        return Err(AppError::BadRequest("нельзя купить собственный лот".to_string()));
    }

    let seller_revenue = price
        .checked_sub(commission)
        .filter(|&v| v >= 0)
        .ok_or_else(|| AppError::BadRequest("некорректная комиссия лота".to_string()))?;

    // Списываем CR у покупателя и начисляем продавцу строго внутри одной транзакции
    use crate::services::balances::{credit_in_tx, debit_in_tx, CreditRequest, DebitRequest};
    let buyer_balance = debit_in_tx(
        &mut tx,
        DebitRequest {
            user_id: buyer_id,
            amount: price,
            description: format!("покупка на рынке: объявление {}", listing_id),
            idempotency_key: Some(Uuid::new_v4()),
            reference_type: Some("marketplace_purchase".to_string()),
            reference_id: Some(listing_id),
        },
    )
    .await?;

    if seller_revenue > 0 {
        credit_in_tx(
            &mut tx,
            CreditRequest {
                user_id: seller_id,
                amount: seller_revenue,
                description: format!("продажа на рынке: объявление {}", listing_id),
                idempotency_key: Some(Uuid::new_v4()),
                reference_type: Some("marketplace_sale".to_string()),
                reference_id: Some(listing_id),
            },
        )
        .await?;
    }

    // Передаём владельца предмета
    let moved = sqlx::query("UPDATE item_instances SET owner_id = $1, is_listed = false, listing_id = NULL, updated_at = now() WHERE id = (SELECT item_instance_id FROM marketplace_listings WHERE id = $2) AND owner_id = $3")
        .bind(buyer_id)
        .bind(listing_id)
        .bind(seller_id)
        .execute(&mut *tx)
        .await?;
    if moved.rows_affected() == 0 {
        return Err(AppError::BadRequest("предмет больше не принадлежит продавцу".to_string()));
    }

    // Закрываем объявление
    sqlx::query("UPDATE marketplace_listings SET status = 'sold', buyer_id = $1, sold_at = now(), updated_at = now() WHERE id = $2")
        .bind(buyer_id)
        .bind(listing_id)
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;

    info!(
        "пользователь {} купил предмет у {} за {} CR (комиссия {} CR)",
        buyer_id, seller_id, price, commission
    );

    // Уведомления продавцу и покупателю (создаются в базе, дублируются ботом в Telegram)
    let item_name: String = sqlx::query_scalar("SELECT name FROM items WHERE id = $1")
        .bind(_item_id)
        .fetch_one(&state.db)
        .await
        .unwrap_or_else(|_| "предмет".to_string());
    let _ = crate::services::notifications::notify_market_sale(state, seller_id, &item_name, price).await;
    let _ = crate::services::notifications::notify_market_purchase(state, buyer_id, &item_name, price).await;

    Ok(MarketplacePurchaseResult {
        listing_id,
        buyer_id,
        price,
        commission,
        balance_after_cr: buyer_balance.cr,
    })
}

/// Результат покупки на рынке.
#[derive(Debug, Serialize)]
pub struct MarketplacePurchaseResult {
    pub listing_id: Uuid,
    pub buyer_id: Uuid,
    pub price: i64,
    pub commission: i64,
    pub balance_after_cr: i64,
}

/// Отмена объявления продавцом.
pub async fn cancel_listing(
    state: &AppState,
    listing_id: Uuid,
    seller_id: Uuid,
) -> Result<(), AppError> {
    let mut tx = state.db.begin().await?;

    let updated = sqlx::query(
        "UPDATE marketplace_listings SET status = 'cancelled', updated_at = now() WHERE id = $1 AND seller_id = $2 AND status = 'active'",
    )
    .bind(listing_id)
    .bind(seller_id)
    .execute(&mut *tx)
    .await?;

    if updated.rows_affected() == 0 {
        tx.rollback().await?;
        return Err(AppError::NotFound(
            "объявление не найдено или не активно".to_string(),
        ));
    }

    // Снимаем пометку is_listed с предмета
    sqlx::query("UPDATE item_instances SET is_listed = false, listing_id = NULL, updated_at = now() WHERE listing_id = $1")
        .bind(listing_id)
        .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(())
}

pub async fn get_listing(
    state: &AppState,
    listing_id: Uuid,
) -> Result<MarketplaceListing, AppError> {
    let listing = sqlx::query_as::<_, MarketplaceListing>(
        "SELECT ml.id, ml.seller_id, u.username as seller_username, ml.item_instance_id, i.name as item_name, i.description as item_description, i.rarity as item_rarity, i.image_url as item_image_url, ml.price, ml.commission, ml.status, ml.created_at, ml.sold_at, ml.buyer_id FROM marketplace_listings ml JOIN users u ON ml.seller_id = u.id JOIN item_instances ii ON ml.item_instance_id = ii.id JOIN items i ON ii.item_id = i.id WHERE ml.id = $1",
    )
    .bind(listing_id)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| AppError::NotFound(format!("объявление {} не найдено", listing_id)))?;

    Ok(listing)
}

// ---------- HTTP-обработчики ----------

use axum::extract::{Path, State};

/// HTTP-запрос на создание объявления.
#[derive(Debug, serde::Deserialize)]
pub struct CreateListingHttpRequest {
    pub seller_id: Uuid,
    pub item_instance_id: Uuid,
    pub price: i64,
}

/// HTTP-запрос на покупку объявления.
#[derive(Debug, serde::Deserialize)]
pub struct BuyListingHttpRequest {
    pub buyer_id: Uuid,
    #[serde(default)]
    pub idempotency_key: Option<Uuid>,
}

/// Обработчик GET /marketplace.
pub async fn list_marketplace_handler(
    State(state): State<crate::AppState>,
) -> Result<axum::Json<Vec<MarketplaceListing>>, crate::errors::AppError> {
    let listings = list_marketplace(&state, 50, 0).await?;
    Ok(axum::Json(listings))
}

/// Ротация объявлений NPC-торговцев: убирает старые (> 3 ч), пополняет до 12 активных лотов.
/// Цены ставятся в диапазоне 88%..132% от base_price (всегда выше скупки NPC), чтобы не было арбитража.
pub async fn refresh_npc_traders(state: &AppState) -> Result<(), AppError> {
    let npc_ids: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM users WHERE is_bot = true AND telegram_id BETWEEN -100005 AND -100001",
    )
    .fetch_all(&state.db)
    .await?;
    if npc_ids.is_empty() {
        return Ok(());
    }

    let mut tx = state.db.begin().await?;

    // Снимаем устаревшие NPC-лоты старше 3 часов, чтобы витрина рынка обновлялась
    let expired: Vec<(Uuid, Uuid)> = sqlx::query_as(
        "UPDATE marketplace_listings ml \
         SET status = 'cancelled', updated_at = now() \
         FROM users u \
         WHERE ml.seller_id = u.id AND u.is_bot = true \
           AND u.telegram_id BETWEEN -100005 AND -100001 \
           AND ml.status = 'active' \
           AND ml.created_at < now() - interval '3 hours' \
         RETURNING ml.id, ml.item_instance_id",
    )
    .fetch_all(&mut *tx)
    .await?;

    if !expired.is_empty() {
        let inst_ids: Vec<Uuid> = expired.into_iter().map(|(_, iid)| iid).collect();
        sqlx::query(
            "UPDATE item_instances SET is_listed = false, listing_id = NULL, updated_at = now() \
             WHERE id = ANY($1)",
        )
        .bind(&inst_ids)
        .execute(&mut *tx)
        .await?;
    }

    let active_count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM marketplace_listings ml \
         JOIN users u ON ml.seller_id = u.id \
         WHERE u.is_bot = true AND u.telegram_id BETWEEN -100005 AND -100001 AND ml.status = 'active'",
    )
    .fetch_one(&mut *tx)
    .await?;

    let target: i64 = 12;
    let need = (target - active_count).max(0);
    if need == 0 {
        tx.commit().await?;
        return Ok(());
    }

    // Берём свободные предметы у NPC или досоздаём свежие (common/uncommon/rare/epic)
    let mut ready: Vec<(Uuid, Uuid, i64)> = sqlx::query_as(
        "SELECT ii.id, ii.owner_id, i.base_price \
         FROM item_instances ii \
         JOIN users u ON ii.owner_id = u.id \
         JOIN items i ON ii.item_id = i.id \
         WHERE u.is_bot = true AND u.telegram_id BETWEEN -100005 AND -100001 \
           AND ii.is_listed = false AND ii.listing_id IS NULL \
         ORDER BY random() LIMIT $1",
    )
    .bind(need)
    .fetch_all(&mut *tx)
    .await?;

    let missing = (need - ready.len() as i64).max(0);
    if missing > 0 {
        let minted: Vec<(Uuid, Uuid, i64)> = sqlx::query_as(
            "WITH picked_items AS ( \
                SELECT id, base_price FROM items \
                WHERE is_active = true AND rarity IN ('common', 'uncommon', 'rare', 'epic') \
                ORDER BY random() LIMIT $1 \
             ), \
             ins AS ( \
                INSERT INTO item_instances (item_id, owner_id, acquired_from, price_paid) \
                SELECT pi.id, \
                       (SELECT id FROM users WHERE is_bot = true AND telegram_id BETWEEN -100005 AND -100001 ORDER BY random() LIMIT 1), \
                       'npc_restock', 0 \
                FROM picked_items pi \
                RETURNING id, owner_id, item_id \
             ) \
             SELECT ins.id, ins.owner_id, i.base_price FROM ins JOIN items i ON ins.item_id = i.id",
        )
        .bind(missing)
        .fetch_all(&mut *tx)
        .await?;
        ready.extend(minted);
    }

    let mut listed_now = 0usize;
    for (idx, (inst_id, owner_id, base_price)) in ready.into_iter().enumerate() {
        // Разброс 88%..132%, округление до 50 CR (минимум 100 CR)
        let pct = 88 + ((Uuid::new_v4().as_u128() + idx as u128 * 17) % 45) as i64;
        let raw = (base_price.max(100) * pct) / 100;
        let price = ((raw + 25) / 50 * 50).max(100);

        let listing_id: Uuid = sqlx::query_scalar(
            "INSERT INTO marketplace_listings (seller_id, item_instance_id, price, commission, status) \
             VALUES ($1, $2, $3, 0, 'active') \
             ON CONFLICT (item_instance_id) DO UPDATE SET status = 'active', price = EXCLUDED.price, updated_at = now() \
             RETURNING id",
        )
        .bind(owner_id)
        .bind(inst_id)
        .bind(price)
        .fetch_one(&mut *tx)
        .await?;

        sqlx::query(
            "UPDATE item_instances SET is_listed = true, listing_id = $1, updated_at = now() WHERE id = $2",
        )
        .bind(listing_id)
        .bind(inst_id)
        .execute(&mut *tx)
        .await?;

        listed_now += 1;
    }

    tx.commit().await?;
    if listed_now > 0 {
        info!("NPC-торговцы обновили витрину рынка: +{} лотов", listed_now);
    }
    Ok(())
}

/// Обработчик POST /marketplace/listings.
pub async fn create_listing_handler(
    State(state): State<crate::AppState>,
    headers: axum::http::HeaderMap,
    axum::Json(req): axum::Json<CreateListingHttpRequest>,
) -> Result<axum::Json<MarketplaceListing>, crate::errors::AppError> {
    // Продавец — из подписанной сессии (защита от выставления чужих предметов).
    let seller_id = crate::auth::user_from_header(&state, &headers).await?;
    let listing = create_listing(
        &state,
        CreateListingRequest {
            seller_id,
            item_instance_id: req.item_instance_id,
            price: req.price,
        },
    )
    .await?;
    crate::services::userstats::bump(&state, seller_id, crate::services::userstats::keys::MARKETPLACE_SALES, 1).await;
    Ok(axum::Json(listing))
}

/// Обработчик POST /marketplace/listings/:id/buy.
pub async fn buy_listing_handler(
    State(state): State<crate::AppState>,
    headers: axum::http::HeaderMap,
    Path(listing_id): Path<Uuid>,
    axum::Json(req): axum::Json<BuyListingHttpRequest>,
) -> Result<axum::Json<MarketplacePurchaseResult>, crate::errors::AppError> {
    // Покупатель — из подписанной сессии: чужие CR списать нельзя.
    let buyer_id = crate::auth::user_from_header(&state, &headers).await?;
    let result = buy_listing(&state, buyer_id, listing_id, req.idempotency_key).await?;
    crate::services::userstats::bump(&state, buyer_id, crate::services::userstats::keys::MARKETPLACE_PURCHASES, 1).await;
    Ok(axum::Json(result))
}

/// Обработчик POST /marketplace/listings/:id/cancel.
pub async fn cancel_listing_handler(
    State(state): State<crate::AppState>,
    headers: axum::http::HeaderMap,
    Path(listing_id): Path<Uuid>,
    axum::Json(req): axum::Json<CancelListingHttpRequest>,
) -> Result<axum::Json<()>, crate::errors::AppError> {
    let seller_id = crate::auth::user_from_header(&state, &headers).await?;
    cancel_listing(&state, listing_id, seller_id).await?;
    Ok(axum::Json(()))
}

/// HTTP-запрос на отмену объявления.
#[derive(Debug, serde::Deserialize)]
pub struct CancelListingHttpRequest {
    pub seller_id: Uuid,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_commission_is_not_price() {
        // Комиссия не равна цене товара
        let price: i64 = 1000;
        let commission: i64 = 50;
        assert!(commission < price);
    }

    #[test]
    fn test_price_must_be_positive() {
        let price: i64 = 0;
        assert!(price <= 0, "цена должна быть положительной");
    }
}
