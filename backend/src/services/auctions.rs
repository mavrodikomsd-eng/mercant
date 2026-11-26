//! Живые аукционы на предметы: создание, ставки с заморозкой CR и авто-завершением по таймеру.

use crate::auth;
use crate::errors::AppError;
use crate::services::balances::{credit_in_tx, debit_in_tx, CreditRequest, DebitRequest};
use crate::services::notifications::{create_notification, deliver_via_telegram_with_path};
use crate::services::promos::post_to_channel;
use crate::AppState;
use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::Json;
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use tracing::{error, info};
use uuid::Uuid;

#[derive(Debug, Serialize, FromRow)]
pub struct AuctionPublic {
    pub id: Uuid,
    pub seller_id: Uuid,
    pub seller_username: Option<String>,
    pub item_instance_id: Uuid,
    pub item_name: String,
    pub item_rarity: String,
    pub item_base_price: i64,
    pub start_price: i64,
    pub min_step: i64,
    pub current_bid: i64,
    pub highest_bidder_id: Option<Uuid>,
    pub highest_bidder_name: Option<String>,
    pub bids_count: i64,
    pub status: String,
    pub ends_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
}

/// GET /auctions — активные и недавние завершённые аукционы.
pub async fn list_auctions_handler(
    State(state): State<AppState>,
) -> Result<Json<Vec<AuctionPublic>>, AppError> {
    let rows = sqlx::query_as::<_, AuctionPublic>(
        "SELECT a.id, a.seller_id, COALESCE(su.username, su.first_name) AS seller_username, \
                a.item_instance_id, i.name AS item_name, i.rarity AS item_rarity, i.base_price AS item_base_price, \
                a.start_price, a.min_step, a.current_bid, a.highest_bidder_id, \
                COALESCE(bu.username, bu.first_name) AS highest_bidder_name, \
                (SELECT COUNT(*) FROM auction_bids ab WHERE ab.auction_id = a.id) AS bids_count, \
                a.status, a.ends_at, a.created_at \
         FROM auctions a \
         JOIN users su ON su.id = a.seller_id \
         JOIN item_instances ii ON ii.id = a.item_instance_id \
         JOIN items i ON i.id = ii.item_id \
         LEFT JOIN users bu ON bu.id = a.highest_bidder_id \
         WHERE a.status = 'active' OR a.finished_at > now() - INTERVAL '24 hours' \
         ORDER BY (a.status = 'active') DESC, a.ends_at ASC \
         LIMIT 40",
    )
    .fetch_all(&state.db)
    .await
    .map_err(AppError::Database)?;

    Ok(Json(rows))
}

#[derive(Debug, Deserialize)]
pub struct CreateAuctionRequest {
    pub item_instance_id: Uuid,
    pub start_price: i64,
    #[serde(default = "default_min_step")]
    pub min_step: i64,
    #[serde(default = "default_duration_hours")]
    pub duration_hours: i64,
    #[serde(default = "default_true")]
    pub announce_channel: bool,
}

fn default_min_step() -> i64 {
    100
}
fn default_duration_hours() -> i64 {
    6
}
fn default_true() -> bool {
    true
}

/// POST /auctions — выставить предмет на аукцион (замораживает предмет как listed).
pub async fn create_auction_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateAuctionRequest>,
) -> Result<Json<AuctionPublic>, AppError> {
    let seller_id = auth::user_from_header(&state, &headers).await?;

    if req.start_price < 100 {
        return Err(AppError::BadRequest(
            "стартовая цена должна быть от 100 CR".to_string(),
        ));
    }
    if req.min_step < 10 {
        return Err(AppError::BadRequest(
            "минимальный шаг ставки — от 10 CR".to_string(),
        ));
    }
    if !(1..=48).contains(&req.duration_hours) {
        return Err(AppError::BadRequest(
            "длительность аукциона — от 1 до 48 часов".to_string(),
        ));
    }

    let mut tx = state.db.begin().await.map_err(AppError::Database)?;

    // Блокируем экземпляр предмета
    let item: Option<(String, String)> = sqlx::query_as(
        "SELECT i.name, i.rarity \
         FROM item_instances ii JOIN items i ON i.id = ii.item_id \
         WHERE ii.id = $1 AND ii.owner_id = $2 AND ii.is_listed = false AND ii.is_locked = false AND ii.listing_id IS NULL \
         FOR UPDATE OF ii",
    )
    .bind(req.item_instance_id)
    .bind(seller_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    let (item_name, item_rarity) = item.ok_or_else(|| {
        AppError::NotFound("предмет не найден у тебя или уже выставлен на рынок".to_string())
    })?;

    let in_trade: (i64,) = sqlx::query_as(
        "SELECT count(*) FROM trade_items ti JOIN trades t ON t.id = ti.trade_id \
         WHERE ti.item_instance_id = $1 AND t.status = 'pending'",
    )
    .bind(req.item_instance_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(AppError::Database)?;
    if in_trade.0 > 0 {
        return Err(AppError::BadRequest(
            "предмет участвует в активном обмене".to_string(),
        ));
    }

    let auction_id = Uuid::new_v4();
    let ends_at = Utc::now() + Duration::hours(req.duration_hours);

    sqlx::query(
        "INSERT INTO auctions (id, seller_id, item_instance_id, start_price, min_step, ends_at) \
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(auction_id)
    .bind(seller_id)
    .bind(req.item_instance_id)
    .bind(req.start_price)
    .bind(req.min_step)
    .bind(ends_at)
    .execute(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    sqlx::query(
        "UPDATE item_instances SET is_listed = true, listing_id = $1, updated_at = now() WHERE id = $2",
    )
    .bind(auction_id)
    .bind(req.item_instance_id)
    .execute(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    tx.commit().await.map_err(AppError::Database)?;

    if req.announce_channel {
        let msg = format!(
            "🔨 Новый аукцион MERCANT!\n\nПредмет: «{}» ({})\nСтарт: {} CR · Шаг: {} CR\nДлительность: {} ч\n\nСделай ставку в Mini App → Рынок → Аукционы!",
            item_name, item_rarity, req.start_price, req.min_step, req.duration_hours
        );
        let st = state.clone();
        tokio::spawn(async move {
            let _ = post_to_channel(&st, &msg).await;
        });
    }

    info!("создан аукцион {} на «{}» от {}", auction_id, item_name, seller_id);
    get_auction(&state, auction_id).await.map(Json)
}

pub async fn get_auction(state: &AppState, auction_id: Uuid) -> Result<AuctionPublic, AppError> {
    sqlx::query_as::<_, AuctionPublic>(
        "SELECT a.id, a.seller_id, COALESCE(su.username, su.first_name) AS seller_username, \
                a.item_instance_id, i.name AS item_name, i.rarity AS item_rarity, i.base_price AS item_base_price, \
                a.start_price, a.min_step, a.current_bid, a.highest_bidder_id, \
                COALESCE(bu.username, bu.first_name) AS highest_bidder_name, \
                (SELECT COUNT(*) FROM auction_bids ab WHERE ab.auction_id = a.id) AS bids_count, \
                a.status, a.ends_at, a.created_at \
         FROM auctions a \
         JOIN users su ON su.id = a.seller_id \
         JOIN item_instances ii ON ii.id = a.item_instance_id \
         JOIN items i ON i.id = ii.item_id \
         LEFT JOIN users bu ON bu.id = a.highest_bidder_id \
         WHERE a.id = $1",
    )
    .bind(auction_id)
    .fetch_optional(&state.db)
    .await
    .map_err(AppError::Database)?
    .ok_or_else(|| AppError::NotFound("аукцион не найден".to_string()))
}

#[derive(Debug, Deserialize)]
pub struct BidRequest {
    pub amount: i64,
}

/// POST /auctions/:id/bid — сделать ставку (списывает CR в эскроу и возвращает ставку прошлому лидеру).
pub async fn place_bid_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(auction_id): Path<Uuid>,
    Json(req): Json<BidRequest>,
) -> Result<Json<AuctionPublic>, AppError> {
    let bidder_id = auth::user_from_header(&state, &headers).await?;

    let mut tx = state.db.begin().await.map_err(AppError::Database)?;

    let row: Option<(Uuid, i64, i64, i64, Option<Uuid>, String, DateTime<Utc>, String)> = sqlx::query_as(
        "SELECT a.seller_id, a.start_price, a.min_step, a.current_bid, a.highest_bidder_id, a.status, a.ends_at, i.name \
         FROM auctions a \
         JOIN item_instances ii ON ii.id = a.item_instance_id \
         JOIN items i ON i.id = ii.item_id \
         WHERE a.id = $1 FOR UPDATE OF a",
    )
    .bind(auction_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    let (seller_id, start_price, min_step, current_bid, prev_bidder, status, ends_at, item_name) =
        row.ok_or_else(|| AppError::NotFound("аукцион не найден".to_string()))?;

    if status != "active" || ends_at <= Utc::now() {
        return Err(AppError::BadRequest("аукцион уже завершён".to_string()));
    }
    if seller_id == bidder_id {
        return Err(AppError::BadRequest(
            "нельзя делать ставки на свой лот".to_string(),
        ));
    }
    if prev_bidder == Some(bidder_id) {
        return Err(AppError::BadRequest(
            "твоя ставка уже лидирует".to_string(),
        ));
    }

    let min_allowed = if current_bid == 0 {
        start_price
    } else {
        current_bid
            .checked_add(min_step)
            .ok_or_else(|| AppError::BadRequest("достигнут лимит ставки".to_string()))?
    };

    if req.amount < min_allowed {
        return Err(AppError::BadRequest(format!(
            "минимальная ставка сейчас — {} CR",
            min_allowed
        )));
    }

    // Списываем новую ставку
    debit_in_tx(
        &mut tx,
        DebitRequest {
            user_id: bidder_id,
            amount: req.amount,
            description: format!("ставка на аукционе «{}»", item_name),
            idempotency_key: Some(Uuid::new_v4()),
            reference_type: Some("auction_bid".to_string()),
            reference_id: Some(auction_id),
        },
    )
    .await?;

    // Возвращаем замороженные CR предыдущему лидеру
    if let Some(old_uid) = prev_bidder {
        if current_bid > 0 {
            credit_in_tx(
                &mut tx,
                CreditRequest {
                    user_id: old_uid,
                    amount: current_bid,
                    description: format!("возврат перебитой ставки на аукционе «{}»", item_name),
                    idempotency_key: Some(Uuid::new_v4()),
                    reference_type: Some("auction_refund".to_string()),
                    reference_id: Some(auction_id),
                },
            )
            .await?;
        }
    }

    // Анти-снайпинг: если осталось меньше 2 минут, продлеваем до +2 мин
    let two_mins = Utc::now() + Duration::minutes(2);
    let new_ends_at = if ends_at < two_mins { two_mins } else { ends_at };

    sqlx::query(
        "UPDATE auctions SET current_bid = $1, highest_bidder_id = $2, ends_at = $3 WHERE id = $4",
    )
    .bind(req.amount)
    .bind(bidder_id)
    .bind(new_ends_at)
    .bind(auction_id)
    .execute(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    sqlx::query("INSERT INTO auction_bids (auction_id, bidder_id, amount) VALUES ($1, $2, $3)")
        .bind(auction_id)
        .bind(bidder_id)
        .bind(req.amount)
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)?;

    tx.commit().await.map_err(AppError::Database)?;

    if let Some(old_uid) = prev_bidder {
        let msg = format!(
            "Твою ставку на аукционе «{}» перебили (новая ставка: {} CR). {} CR возвращены на баланс.",
            item_name, req.amount, current_bid
        );
        let st = state.clone();
        tokio::spawn(async move {
            let _ = create_notification(&st, old_uid, "trade", "Ставка перебита", &msg, Some(serde_json::json!({ "auction_id": auction_id }))).await;
            let _ = deliver_via_telegram_with_path(&st, old_uid, &format!("🔨 {}", msg), "/market").await;
        });
    }

    get_auction(&state, auction_id).await.map(Json)
}

/// POST /auctions/:id/cancel — отменить аукцион (только продавец и если ставок ещё не было).
pub async fn cancel_auction_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(auction_id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, AppError> {
    let seller_id = auth::user_from_header(&state, &headers).await?;

    let mut tx = state.db.begin().await.map_err(AppError::Database)?;
    let row: Option<(Uuid, Uuid, Option<Uuid>, String)> = sqlx::query_as(
        "SELECT seller_id, item_instance_id, highest_bidder_id, status FROM auctions WHERE id = $1 FOR UPDATE",
    )
    .bind(auction_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    let (owner, instance_id, bidder, status) =
        row.ok_or_else(|| AppError::NotFound("аукцион не найден".to_string()))?;

    if owner != seller_id {
        return Err(AppError::BadRequest("это не твой аукцион".to_string()));
    }
    if status != "active" {
        return Err(AppError::BadRequest("аукцион уже завершён".to_string()));
    }
    if bidder.is_some() {
        return Err(AppError::BadRequest(
            "нельзя отменить аукцион, когда уже есть ставки".to_string(),
        ));
    }

    sqlx::query("UPDATE auctions SET status = 'cancelled', finished_at = now() WHERE id = $1")
        .bind(auction_id)
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)?;

    sqlx::query("UPDATE item_instances SET is_listed = false, listing_id = NULL, updated_at = now() WHERE id = $1")
        .bind(instance_id)
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)?;

    tx.commit().await.map_err(AppError::Database)?;

    Ok(Json(serde_json::json!({ "ok": true })))
}

/// Фоновое завершение истёкших аукционов.
pub async fn finish_due_auctions(state: &AppState) {
    let due_ids: Vec<(Uuid,)> = match sqlx::query_as(
        "SELECT id FROM auctions WHERE status = 'active' AND ends_at <= now() LIMIT 20",
    )
    .fetch_all(&state.db)
    .await
    {
        Ok(r) => r,
        Err(e) => {
            error!("ошибка выборки истёкших аукционов: {e}");
            return;
        }
    };

    for (auction_id,) in due_ids {
        if let Err(e) = settle_one_auction(state, auction_id).await {
            error!("ошибка завершения аукциона {}: {e}", auction_id);
        }
    }
}

async fn settle_one_auction(state: &AppState, auction_id: Uuid) -> Result<(), AppError> {
    let mut tx = state.db.begin().await.map_err(AppError::Database)?;

    let row: Option<(Uuid, Uuid, i64, Option<Uuid>, String, String)> = sqlx::query_as(
        "SELECT a.seller_id, a.item_instance_id, a.current_bid, a.highest_bidder_id, a.status, i.name \
         FROM auctions a \
         JOIN item_instances ii ON ii.id = a.item_instance_id \
         JOIN items i ON i.id = ii.item_id \
         WHERE a.id = $1 FOR UPDATE OF a",
    )
    .bind(auction_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    let (seller_id, instance_id, winning_bid, winner_opt, status, item_name) = match row {
        Some(r) => r,
        None => return Ok(()),
    };
    if status != "active" {
        return Ok(());
    }

    if let Some(winner_id) = winner_opt {
        let premium: bool = sqlx::query_scalar(
            "SELECT COALESCE((SELECT premium_until > now() FROM user_profiles WHERE user_id = $1), false)",
        )
        .bind(seller_id)
        .fetch_one(&mut *tx)
        .await
        .unwrap_or(false);
        let commission = (winning_bid as f64 * if premium { 0.03 } else { 0.05 }).round().max(1.0) as i64;
        let revenue = winning_bid.saturating_sub(commission).max(1);

        credit_in_tx(
            &mut tx,
            CreditRequest {
                user_id: seller_id,
                amount: revenue,
                description: format!("продажа на аукционе «{}» (комиссия {} CR)", item_name, commission),
                idempotency_key: Some(Uuid::new_v4()),
                reference_type: Some("auction_sale".to_string()),
                reference_id: Some(auction_id),
            },
        )
        .await?;

        sqlx::query(
            "UPDATE item_instances SET owner_id = $1, is_listed = false, listing_id = NULL, acquired_from = 'auction', price_paid = $2, updated_at = now() WHERE id = $3",
        )
        .bind(winner_id)
        .bind(winning_bid)
        .bind(instance_id)
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)?;

        sqlx::query("UPDATE auctions SET status = 'finished', finished_at = now() WHERE id = $1")
            .bind(auction_id)
            .execute(&mut *tx)
            .await
            .map_err(AppError::Database)?;

        tx.commit().await.map_err(AppError::Database)?;

        let win_msg = format!("Ты выиграл аукцион на «{}» за {} CR! Предмет уже в инвентаре.", item_name, winning_bid);
        let sell_msg = format!("Аукцион на «{}» завершён за {} CR. Получено {} CR (комиссия {} CR).", item_name, winning_bid, revenue, commission);
        let meta = Some(serde_json::json!({ "auction_id": auction_id }));
        let _ = create_notification(state, winner_id, "purchase", "Победа на аукционе", &win_msg, meta.clone()).await;
        let _ = deliver_via_telegram_with_path(state, winner_id, &format!("🏆 {}", win_msg), "/inventory").await;
        let _ = create_notification(state, seller_id, "purchase", "Аукцион завершён", &sell_msg, meta).await;
        let _ = deliver_via_telegram_with_path(state, seller_id, &format!("🔨 {}", sell_msg), "/market").await;
    } else {
        sqlx::query(
            "UPDATE item_instances SET is_listed = false, listing_id = NULL, updated_at = now() WHERE id = $1",
        )
        .bind(instance_id)
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)?;

        sqlx::query("UPDATE auctions SET status = 'finished', finished_at = now() WHERE id = $1")
            .bind(auction_id)
            .execute(&mut *tx)
            .await
            .map_err(AppError::Database)?;

        tx.commit().await.map_err(AppError::Database)?;

        let msg = format!("Аукцион на «{}» завершился без ставок — предмет вернулся в инвентарь.", item_name);
        let _ = create_notification(state, seller_id, "event", "Аукцион без ставок", &msg, Some(serde_json::json!({ "auction_id": auction_id }))).await;
    }

    Ok(())
}
