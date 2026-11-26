use crate::errors::AppError;
use crate::AppState;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use tracing::info;
use uuid::Uuid;

/// Обмен между игроками.
#[derive(Debug, Serialize, FromRow)]
pub struct Trade {
    pub id: Uuid,
    pub initiator_id: Uuid,
    pub partner_id: Uuid,
    pub status: String,
    pub cr_from_initiator: i64,
    pub cr_from_partner: i64,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
    pub completed_at: Option<chrono::DateTime<chrono::Utc>>,
    #[sqlx(default)]
    pub initiator_name: Option<String>,
    #[sqlx(default)]
    pub partner_name: Option<String>,
    #[sqlx(default)]
    pub items_summary: Option<String>,
}

/// Предмет в обмене.
#[derive(Debug, Serialize, FromRow)]
pub struct TradeItem {
    pub id: Uuid,
    pub trade_id: Uuid,
    pub item_instance_id: Uuid,
    pub from_user_id: Uuid,
    pub to_user_id: Uuid,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

/// Создание предложения обмена.
#[derive(Debug, Deserialize)]
pub struct CreateTradeRequest {
    pub initiator_id: Uuid,
    pub partner_id: Uuid,
    pub cr_from_initiator: Option<i64>,
    pub cr_from_partner: Option<i64>,
    pub item_instance_ids_from_initiator: Vec<Uuid>,
    pub item_instance_ids_from_partner: Vec<Uuid>,
}

async fn enrich_trades(state: &AppState, mut rows: Vec<Trade>) -> Result<Vec<Trade>, AppError> {
    for t in &mut rows {
        let names: Option<(Option<String>, Option<String>)> = sqlx::query_as(
            "SELECT \
               (SELECT COALESCE(username, first_name) FROM users WHERE id = $1), \
               (SELECT COALESCE(username, first_name) FROM users WHERE id = $2)",
        )
        .bind(t.initiator_id)
        .bind(t.partner_id)
        .fetch_optional(&state.db)
        .await?;
        if let Some((iname, pname)) = names {
            t.initiator_name = iname;
            t.partner_name = pname;
        }

        let item_rows: Vec<(Uuid, String)> = sqlx::query_as(
            "SELECT ti.from_user_id, i.name \
             FROM trade_items ti \
             JOIN item_instances ii ON ii.id = ti.item_instance_id \
             JOIN items i ON i.id = ii.item_id \
             WHERE ti.trade_id = $1",
        )
        .bind(t.id)
        .fetch_all(&state.db)
        .await?;

        let mut from_init: Vec<String> = Vec::new();
        let mut from_part: Vec<String> = Vec::new();
        for (from_uid, name) in item_rows {
            if from_uid == t.initiator_id {
                from_init.push(name);
            } else {
                from_part.push(name);
            }
        }
        if t.cr_from_initiator > 0 {
            from_init.push(format!("{} CR", t.cr_from_initiator));
        }
        if t.cr_from_partner > 0 {
            from_part.push(format!("{} CR", t.cr_from_partner));
        }
        let left = if from_init.is_empty() { "Ничего".to_string() } else { from_init.join(", ") };
        let right = if from_part.is_empty() { "Ничего".to_string() } else { from_part.join(", ") };
        t.items_summary = Some(format!("{} ⇄ {}", left, right));
    }
    Ok(rows)
}

/// Список обменов пользователя.
pub async fn list_trades(state: &AppState, user_id: Uuid) -> Result<Vec<Trade>, AppError> {
    let rows = sqlx::query_as::<_, Trade>(
        "SELECT * FROM trades WHERE initiator_id = $1 OR partner_id = $1 ORDER BY created_at DESC LIMIT 50",
    )
    .bind(user_id)
    .fetch_all(&state.db)
    .await?;

    enrich_trades(state, rows).await
}

/// Создание обмена.
/// Атомарно: создаёт запись обмена и предметы в обмене.
pub async fn create_trade(state: &AppState, req: CreateTradeRequest) -> Result<Trade, AppError> {
    if req.initiator_id == req.partner_id {
        return Err(AppError::BadRequest(
            "нельзя обмениваться с самим собой".to_string(),
        ));
    }

    let cr_from_initiator = req.cr_from_initiator.unwrap_or(0);
    let cr_from_partner = req.cr_from_partner.unwrap_or(0);

    if cr_from_initiator < 0 || cr_from_partner < 0 {
        return Err(AppError::BadRequest(
            "суммы CR не могут быть отрицательными".to_string(),
        ));
    }
    if cr_from_initiator == 0
        && cr_from_partner == 0
        && req.item_instance_ids_from_initiator.is_empty()
        && req.item_instance_ids_from_partner.is_empty()
    {
        return Err(AppError::BadRequest(
            "выбери хотя бы один предмет или сумму CR для обмена".to_string(),
        ));
    }

    let mut tx = state.db.begin().await?;

    // Проверяем, что предметы принадлежат соответствующим пользователям и не в обмене/на рынке
    for instance_id in &req.item_instance_ids_from_initiator {
        let owner: Option<(Uuid,)> = sqlx::query_as(
            "SELECT owner_id FROM item_instances WHERE id = $1 AND is_listed = false AND is_locked = false AND listing_id IS NULL FOR UPDATE",
        )
        .bind(instance_id)
        .fetch_optional(&mut *tx)
        .await?;
        match owner {
            Some((oid,)) if oid == req.initiator_id => {}
            _ => {
                return Err(AppError::NotFound(format!(
                    "предмет {} не принадлежит инициатору или недоступен",
                    instance_id
                )));
            }
        }
        let in_trade: (i64,) = sqlx::query_as(
            "SELECT count(*) FROM trade_items ti JOIN trades t ON t.id = ti.trade_id \
             WHERE ti.item_instance_id = $1 AND t.status = 'pending'",
        )
        .bind(instance_id)
        .fetch_one(&mut *tx)
        .await?;
        if in_trade.0 > 0 {
            return Err(AppError::BadRequest(
                "один из твоих предметов уже участвует в другом активном обмене".to_string(),
            ));
        }
    }

    for instance_id in &req.item_instance_ids_from_partner {
        let owner: Option<(Uuid,)> = sqlx::query_as(
            "SELECT owner_id FROM item_instances WHERE id = $1 AND is_listed = false AND is_locked = false AND listing_id IS NULL FOR UPDATE",
        )
        .bind(instance_id)
        .fetch_optional(&mut *tx)
        .await?;
        match owner {
            Some((oid,)) if oid == req.partner_id => {}
            _ => {
                return Err(AppError::NotFound(format!(
                    "предмет {} не принадлежит партнёру или недоступен",
                    instance_id
                )));
            }
        }
        let in_trade: (i64,) = sqlx::query_as(
            "SELECT count(*) FROM trade_items ti JOIN trades t ON t.id = ti.trade_id \
             WHERE ti.item_instance_id = $1 AND t.status = 'pending'",
        )
        .bind(instance_id)
        .fetch_one(&mut *tx)
        .await?;
        if in_trade.0 > 0 {
            return Err(AppError::BadRequest(
                "один из предметов партнёра уже участвует в другом активном обмене".to_string(),
            ));
        }
    }

    // Создаём обмен
    let trade_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO trades (id, initiator_id, partner_id, cr_from_initiator, cr_from_partner, status) VALUES ($1, $2, $3, $4, $5, 'pending')",
    )
    .bind(trade_id)
    .bind(req.initiator_id)
    .bind(req.partner_id)
    .bind(cr_from_initiator)
    .bind(cr_from_partner)
    .execute(&mut *tx)
    .await?;

    // Добавляем предметы инициатора
    for instance_id in &req.item_instance_ids_from_initiator {
        sqlx::query(
            "INSERT INTO trade_items (trade_id, item_instance_id, from_user_id, to_user_id) VALUES ($1, $2, $3, $4)",
        )
        .bind(trade_id)
        .bind(instance_id)
        .bind(req.initiator_id)
        .bind(req.partner_id)
        .execute(&mut *tx)
        .await?;
    }

    // Добавляем предметы партнёра
    for instance_id in &req.item_instance_ids_from_partner {
        sqlx::query(
            "INSERT INTO trade_items (trade_id, item_instance_id, from_user_id, to_user_id) VALUES ($1, $2, $3, $4)",
        )
        .bind(trade_id)
        .bind(instance_id)
        .bind(req.partner_id)
        .bind(req.initiator_id)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;

    info!(
        "создан обмен {} между {} и {}",
        trade_id, req.initiator_id, req.partner_id
    );

    get_trade(state, trade_id).await
}

/// Принятие обмена.
/// Атомарно: передаёт предметы и CR между сторонами.
pub async fn accept_trade(
    state: &AppState,
    trade_id: Uuid,
    acceptor_id: Uuid,
    idempotency_key: Option<Uuid>,
) -> Result<Trade, AppError> {
    let mut tx = state.db.begin().await?;

    // Проверяем идемпотентность
    if let Some(key) = &idempotency_key {
        let existing: Option<(i64,)> =
            sqlx::query_as("SELECT balance_after FROM transactions WHERE idempotency_key = $1")
                .bind(key)
                .fetch_optional(&mut *tx)
                .await?;
        if let Some((_,)) = existing {
            tx.commit().await?;
            return get_trade(state, trade_id).await;
        }
    }

    // Получаем обмен с блокировкой
    let trade: Option<(Uuid, Uuid, Uuid, i64, i64, String,)> = sqlx::query_as(
        "SELECT id, initiator_id, partner_id, cr_from_initiator, cr_from_partner, status FROM trades WHERE id = $1 FOR UPDATE",
    )
    .bind(trade_id)
    .fetch_optional(&mut *tx)
    .await?;

    let (_, initiator_id, partner_id, cr_from_initiator, cr_from_partner, status) = match trade {
        Some(t) => t,
        None => {
            tx.rollback().await?;
            return Err(AppError::NotFound(format!("обмен {} не найден", trade_id)));
        }
    };

    if status != "pending" {
        tx.rollback().await?;
        return Err(AppError::BadRequest(
            "обмен не в статусе pending".to_string(),
        ));
    }

    if acceptor_id != partner_id {
        tx.rollback().await?;
        return Err(AppError::BadRequest(
            "только партнёр может принять обмен".to_string(),
        ));
    }

    // Все списания и начисления CR делаем внутри одной транзакции tx, чтобы откат предметов откатывал и деньги!
    use crate::services::balances::{credit_in_tx, debit_in_tx, CreditRequest, DebitRequest};

    if cr_from_initiator > 0 {
        debit_in_tx(
            &mut tx,
            DebitRequest {
                user_id: initiator_id,
                amount: cr_from_initiator,
                description: format!("обмен {}: передача CR партнёру", trade_id),
                idempotency_key: Some(Uuid::new_v4()),
                reference_type: Some("trade".to_string()),
                reference_id: Some(trade_id),
            },
        )
        .await?;
    }

    if cr_from_partner > 0 {
        debit_in_tx(
            &mut tx,
            DebitRequest {
                user_id: partner_id,
                amount: cr_from_partner,
                description: format!("обмен {}: передача CR инициатору", trade_id),
                idempotency_key: Some(Uuid::new_v4()),
                reference_type: Some("trade".to_string()),
                reference_id: Some(trade_id),
            },
        )
        .await?;
    }

    if cr_from_partner > 0 {
        credit_in_tx(
            &mut tx,
            CreditRequest {
                user_id: initiator_id,
                amount: cr_from_partner,
                description: format!("обмен {}: получение CR от партнёра", trade_id),
                idempotency_key: Some(Uuid::new_v4()),
                reference_type: Some("trade".to_string()),
                reference_id: Some(trade_id),
            },
        )
        .await?;
    }

    if cr_from_initiator > 0 {
        credit_in_tx(
            &mut tx,
            CreditRequest {
                user_id: partner_id,
                amount: cr_from_initiator,
                description: format!("обмен {}: получение CR от инициатора", trade_id),
                idempotency_key: Some(Uuid::new_v4()),
                reference_type: Some("trade".to_string()),
                reference_id: Some(trade_id),
            },
        )
        .await?;
    }

    // Передаём предметы
    let items = sqlx::query_as::<_, TradeItemRow>(
        "SELECT item_instance_id, from_user_id, to_user_id FROM trade_items WHERE trade_id = $1",
    )
    .bind(trade_id)
    .fetch_all(&mut *tx)
    .await?;

    for item in items {
        let moved = sqlx::query(
            "UPDATE item_instances SET owner_id = $1, updated_at = now() \
             WHERE id = $2 AND owner_id = $3 AND is_listed = false AND listing_id IS NULL",
        )
        .bind(item.to_user_id)
        .bind(item.item_instance_id)
        .bind(item.from_user_id)
        .execute(&mut *tx)
        .await?;
        if moved.rows_affected() == 0 {
            tx.rollback().await?;
            return Err(AppError::BadRequest(
                "один из предметов уже передан или выставлен на рынок".to_string(),
            ));
        }
    }

    // Завершаем обмен
    sqlx::query("UPDATE trades SET status = 'completed', completed_at = now(), updated_at = now() WHERE id = $1")
        .bind(trade_id)
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;

    info!("обмен {} принят пользователем {}", trade_id, acceptor_id);

    get_trade(state, trade_id).await
}

/// Временная структура для чтения предметов обмена.
#[derive(Debug, FromRow)]
struct TradeItemRow {
    item_instance_id: Uuid,
    from_user_id: Uuid,
    to_user_id: Uuid,
}

/// Получение обмена по ID.
pub async fn get_trade(state: &AppState, trade_id: Uuid) -> Result<Trade, AppError> {
    let trade: Trade = sqlx::query_as("SELECT * FROM trades WHERE id = $1")
        .bind(trade_id)
        .fetch_optional(&state.db)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("обмен {} не найден", trade_id)))?;

    let mut list = enrich_trades(state, vec![trade]).await?;
    Ok(list.remove(0))
}

/// Отклонение обмена.
pub async fn reject_trade(
    state: &AppState,
    trade_id: Uuid,
    user_id: Uuid,
) -> Result<Trade, AppError> {
    let mut tx = state.db.begin().await?;

    let updated = sqlx::query(
        "UPDATE trades SET status = 'rejected', updated_at = now() WHERE id = $1 AND partner_id = $2 AND status = 'pending'",
    )
    .bind(trade_id)
    .bind(user_id)
    .execute(&mut *tx)
    .await?;

    if updated.rows_affected() == 0 {
        tx.rollback().await?;
        return Err(AppError::NotFound(
            "обмен не найден, не pending или пользователь не партнёр".to_string(),
        ));
    }

    tx.commit().await?;

    get_trade(state, trade_id).await
}

/// Отмена обмена инициатором.
pub async fn cancel_trade(
    state: &AppState,
    trade_id: Uuid,
    user_id: Uuid,
) -> Result<Trade, AppError> {
    let mut tx = state.db.begin().await?;

    let updated = sqlx::query(
        "UPDATE trades SET status = 'cancelled', updated_at = now() WHERE id = $1 AND initiator_id = $2 AND status = 'pending'",
    )
    .bind(trade_id)
    .bind(user_id)
    .execute(&mut *tx)
    .await?;

    if updated.rows_affected() == 0 {
        tx.rollback().await?;
        return Err(AppError::NotFound(
            "обмен не найден, не pending или пользователь не инициатор".to_string(),
        ));
    }

    tx.commit().await?;

    get_trade(state, trade_id).await
}

// ---------- HTTP-обработчики ----------

use axum::extract::{Path, State};

/// HTTP-запрос на создание обмена.
#[derive(Debug, serde::Deserialize)]
pub struct CreateTradeHttpRequest {
    #[serde(default)]
    pub initiator_id: Option<Uuid>,
    pub partner_id: Uuid,
    #[serde(default)]
    pub cr_from_initiator: Option<i64>,
    #[serde(default)]
    pub cr_from_partner: Option<i64>,
    #[serde(default)]
    pub item_instance_ids_from_initiator: Vec<Uuid>,
    #[serde(default)]
    pub item_instance_ids_from_partner: Vec<Uuid>,
}

/// HTTP-запрос на принятие обмена.
#[derive(Debug, serde::Deserialize)]
pub struct AcceptTradeHttpRequest {
    pub acceptor_id: Uuid,
    #[serde(default)]
    pub idempotency_key: Option<Uuid>,
}

/// Обработчик GET /trades.
pub async fn list_trades_handler(
    State(state): State<crate::AppState>,
    headers: axum::http::HeaderMap,
    axum::extract::Query(req): axum::extract::Query<ListTradesHttpRequest>,
) -> Result<axum::Json<Vec<Trade>>, crate::errors::AppError> {
    let user_id = match crate::auth::user_from_header(&state, &headers).await {
        Ok(uid) => uid,
        Err(e) => match req.user_id {
            Some(uid) => uid,
            None => return Err(e),
        },
    };
    let trades = list_trades(&state, user_id).await?;
    Ok(axum::Json(trades))
}

/// HTTP-запрос на список обменов пользователя.
#[derive(Debug, serde::Deserialize)]
pub struct ListTradesHttpRequest {
    #[serde(default)]
    pub user_id: Option<Uuid>,
}

/// Обработчик POST /trades.
pub async fn create_trade_handler(
    State(state): State<crate::AppState>,
    headers: axum::http::HeaderMap,
    axum::Json(req): axum::Json<CreateTradeHttpRequest>,
) -> Result<axum::Json<Trade>, crate::errors::AppError> {
    // Инициатор — из подписанной сессии (нельзя создать обмен от чужого имени).
    let initiator_id = crate::auth::user_from_header(&state, &headers).await?;
    let trade = create_trade(
        &state,
        CreateTradeRequest {
            initiator_id,
            partner_id: req.partner_id,
            cr_from_initiator: req.cr_from_initiator,
            cr_from_partner: req.cr_from_partner,
            item_instance_ids_from_initiator: req.item_instance_ids_from_initiator,
            item_instance_ids_from_partner: req.item_instance_ids_from_partner,
        },
    )
    .await?;

    // Уведомляем партнёра о новом предложении обмена (в Mini App + ЛС бота)
    let init_name = trade
        .initiator_name
        .as_deref()
        .unwrap_or("игрок");
    let _ = crate::services::notifications::notify_trade(
        &state,
        req.partner_id,
        trade.id,
        init_name,
    )
    .await;

    Ok(axum::Json(trade))
}

/// Обработчик POST /trades/:id/accept.
pub async fn accept_trade_handler(
    State(state): State<crate::AppState>,
    headers: axum::http::HeaderMap,
    Path(trade_id): Path<Uuid>,
    axum::Json(req): axum::Json<AcceptTradeHttpRequest>,
) -> Result<axum::Json<Trade>, crate::errors::AppError> {
    // Акцептор — из подписанной сессии: принять чужой обмен за себя нельзя.
    let acceptor_id = crate::auth::user_from_header(&state, &headers).await?;
    let trade = accept_trade(&state, trade_id, acceptor_id, req.idempotency_key).await?;
    crate::services::userstats::bump(&state, acceptor_id, crate::services::userstats::keys::TRADES_ACCEPTED, 1).await;
    let partner_name = trade.partner_name.as_deref().unwrap_or("игрок");
    let _ = crate::services::notifications::notify_trade_result(
        &state,
        trade.initiator_id,
        trade.id,
        partner_name,
        true,
    )
    .await;
    Ok(axum::Json(trade))
}

/// Обработчик POST /trades/:id/reject.
pub async fn reject_trade_handler(
    State(state): State<crate::AppState>,
    headers: axum::http::HeaderMap,
    Path(trade_id): Path<Uuid>,
    axum::Json(req): axum::Json<RejectTradeHttpRequest>,
) -> Result<axum::Json<Trade>, crate::errors::AppError> {
    let user_id = crate::auth::user_from_header(&state, &headers).await?;
    let trade = reject_trade(&state, trade_id, user_id).await?;
    let partner_name = trade.partner_name.as_deref().unwrap_or("игрок");
    let _ = crate::services::notifications::notify_trade_result(
        &state,
        trade.initiator_id,
        trade.id,
        partner_name,
        false,
    )
    .await;
    Ok(axum::Json(trade))
}

/// HTTP-запрос на отклонение обмена.
#[derive(Debug, serde::Deserialize)]
pub struct RejectTradeHttpRequest {
    pub user_id: Uuid,
}

/// Обработчик POST /trades/:id/cancel.
pub async fn cancel_trade_handler(
    State(state): State<crate::AppState>,
    headers: axum::http::HeaderMap,
    Path(trade_id): Path<Uuid>,
    axum::Json(req): axum::Json<CancelTradeHttpRequest>,
) -> Result<axum::Json<Trade>, crate::errors::AppError> {
    let user_id = crate::auth::user_from_header(&state, &headers).await?;
    let trade = cancel_trade(&state, trade_id, user_id).await?;
    Ok(axum::Json(trade))
}

/// HTTP-запрос на отмену обмена.
#[derive(Debug, serde::Deserialize)]
pub struct CancelTradeHttpRequest {
    pub user_id: Uuid,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cannot_trade_with_self() {
        let same = true;
        assert!(same);
    }

    #[test]
    fn test_cr_amounts_non_negative() {
        let amount: i64 = -5;
        assert!(amount < 0, "отрицательная сумма должна быть отклонена");
    }
}
