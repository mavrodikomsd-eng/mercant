use crate::errors::AppError;
use crate::services::balances::{credit_in_tx, debit_in_tx, CreditRequest, DebitRequest};
use crate::AppState;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use tracing::info;
use uuid::Uuid;

pub const MAX_BUSINESS_LEVEL: i32 = 15;
pub const MAX_BUSINESSES_PER_USER: i64 = 4;

/// Серверные параметры типов предприятий: (стоимость, базовый доход/ч, базовый расход/ч, вместимость).
pub fn business_spec(kind: &str) -> Result<(i64, i64, i64, i32), AppError> {
    match kind {
        "shop" => Ok((4000, 95, 25, 100)),       // чистыми +70 CR/ч (~57ч окупаемость)
        "warehouse" => Ok((5000, 110, 25, 200)), // чистыми +85 CR/ч (~59ч окупаемость)
        "production" => Ok((6500, 145, 40, 150)),// чистыми +105 CR/ч (~62ч окупаемость)
        "finance" => Ok((9000, 200, 60, 200)),   // чистыми +140 CR/ч (~64ч окупаемость)
        _ => Err(AppError::BadRequest(format!(
            "неизвестный тип предприятия: {}",
            kind
        ))),
    }
}

/// Линейный серверный расчёт характеристик предприятия для заданного уровня (без экспоненты).
pub fn business_level_stats(kind: &str, level: i32) -> Result<(i64, i64, i64), AppError> {
    let (_, base_inc, base_exp, _) = business_spec(kind)?;
    let lvl = level.clamp(1, MAX_BUSINESS_LEVEL) as f64;
    let inc = ((base_inc as f64) * (1.0 + 0.30 * (lvl - 1.0))).round() as i64;
    let exp = ((base_exp as f64) * (1.0 + 0.35 * (lvl - 1.0))).round() as i64;
    let net = (inc - exp).max(1);
    let max_acc = net * 10;
    Ok((inc, exp, max_acc))
}

/// Серверная стоимость улучшения предприятия с `current_level` до `current_level + 1`.
pub fn business_upgrade_cost(kind: &str, current_level: i32) -> Result<i64, AppError> {
    if current_level >= MAX_BUSINESS_LEVEL {
        return Err(AppError::BadRequest(format!(
            "достигнут максимальный уровень предприятия ({})",
            MAX_BUSINESS_LEVEL
        )));
    }
    let (base_cost, _, _, _) = business_spec(kind)?;
    let lvl = current_level.max(1) as f64;
    Ok(((base_cost as f64) * 0.65 * lvl).round().max(500.0) as i64)
}

/// Предприятие игрока.
#[derive(Debug, Serialize, FromRow)]
pub struct Business {
    pub id: Uuid,
    pub owner_id: Uuid,
    pub r#type: String,
    pub name: String,
    pub level: i32,
    pub income_per_interval: i64,
    pub expenses_per_interval: i64,
    pub capacity: i32,
    pub efficiency: i32,
    pub last_calculated_at: Option<chrono::DateTime<chrono::Utc>>,
    pub accumulated_income: i64,
    pub max_accumulated_income: i64,
    pub state: String,
    pub purchased_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

/// Создание предприятия (покупка готового или строительство с нуля).
#[derive(Debug, Deserialize)]
pub struct CreateBusinessRequest {
    pub owner_id: Uuid,
    pub r#type: String,
    pub name: String,
    pub cost: i64,
}

/// Улучшение предприятия.
#[derive(Debug, Deserialize)]
pub struct UpgradeBusinessRequest {
    pub business_id: Uuid,
    pub owner_id: Uuid,
    pub upgrade_type: String,
    pub cost: i64,
    pub effect: serde_json::Value,
}

/// Список предприятий пользователя.
pub async fn list_businesses(state: &AppState, owner_id: Uuid) -> Result<Vec<Business>, AppError> {
    let rows = sqlx::query_as::<_, Business>(
        "SELECT * FROM businesses WHERE owner_id = $1 ORDER BY purchased_at DESC",
    )
    .bind(owner_id)
    .fetch_all(&state.db)
    .await?;

    Ok(rows)
}

/// Получение предприятия по ID с проверкой владельца.
pub async fn get_business(
    state: &AppState,
    business_id: Uuid,
    owner_id: Uuid,
) -> Result<Business, AppError> {
    let business: Business =
        sqlx::query_as("SELECT * FROM businesses WHERE id = $1 AND owner_id = $2")
            .bind(business_id)
            .bind(owner_id)
            .fetch_optional(&state.db)
            .await?
            .ok_or_else(|| {
                AppError::NotFound(format!(
                    "предприятие {} не найдено у пользователя {}",
                    business_id, owner_id
                ))
            })?;

    Ok(business)
}

/// Покупка или постройка предприятия (цена и характеристики строго на сервере).
pub async fn create_business(
    state: &AppState,
    req: CreateBusinessRequest,
) -> Result<Business, AppError> {
    let (server_cost, income, expenses, capacity) = business_spec(&req.r#type)?;
    let (_, _, max_accumulated) = business_level_stats(&req.r#type, 1)?;
    let name = req.name.trim().to_string();
    if name.is_empty() || name.chars().count() > 60 {
        return Err(AppError::BadRequest(
            "название предприятия должно быть от 1 до 60 символов".to_string(),
        ));
    }

    let mut tx = state.db.begin().await.map_err(AppError::Database)?;

    // Списываем CR по серверной цене (блокирует строку баланса — исключает гонку слотов)
    debit_in_tx(
        &mut tx,
        DebitRequest {
            user_id: req.owner_id,
            amount: server_cost,
            description: format!("покупка предприятия: {}", name),
            idempotency_key: Some(Uuid::new_v4()),
            reference_type: Some("business_purchase".to_string()),
            reference_id: None,
        },
    )
    .await?;

    let existing_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM businesses WHERE owner_id = $1")
            .bind(req.owner_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(AppError::Database)?;
    if existing_count >= MAX_BUSINESSES_PER_USER {
        return Err(AppError::BadRequest(format!(
            "максимум {} предприятия на игрока — сначала продай одно из текущих",
            MAX_BUSINESSES_PER_USER
        )));
    }

    let business_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO businesses (id, owner_id, type, name, level, income_per_interval, expenses_per_interval, capacity, efficiency, max_accumulated_income, state) VALUES ($1, $2, $3, $4, 1, $5, $6, $7, 100, $8, 'active')",
    )
    .bind(business_id)
    .bind(req.owner_id)
    .bind(&req.r#type)
    .bind(&name)
    .bind(income)
    .bind(expenses)
    .bind(capacity)
    .bind(max_accumulated)
    .execute(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    tx.commit().await.map_err(AppError::Database)?;

    info!(
        "пользователь {} купил предприятие {} типа {} за {} CR",
        req.owner_id, name, req.r#type, server_cost
    );

    get_business(state, business_id, req.owner_id).await
}

/// Улучшение предприятия (цена и бонусы строго серверные, линейный рост, потолок 15 ур.).
pub async fn upgrade_business(
    state: &AppState,
    req: UpgradeBusinessRequest,
) -> Result<Business, AppError> {
    let mut tx = state.db.begin().await.map_err(AppError::Database)?;

    // Получаем предприятие с блокировкой
    let business: Option<(String, i32, i32, i32)> = sqlx::query_as(
        "SELECT type, level, efficiency, capacity FROM businesses WHERE id = $1 AND owner_id = $2 FOR UPDATE",
    )
    .bind(req.business_id)
    .bind(req.owner_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    let (kind, level, efficiency, capacity) = match business {
        Some(b) => b,
        None => {
            return Err(AppError::NotFound(format!(
                "предприятие {} не найдено у пользователя {}",
                req.business_id, req.owner_id
            )));
        }
    };

    let server_cost = business_upgrade_cost(&kind, level)?;
    let new_level = level + 1;
    let (new_income, new_expenses, new_max_accumulated) = business_level_stats(&kind, new_level)?;

    // Списываем CR по серверной цене
    debit_in_tx(
        &mut tx,
        DebitRequest {
            user_id: req.owner_id,
            amount: server_cost,
            description: format!("улучшение предприятия {} до ур. {}", req.business_id, new_level),
            idempotency_key: Some(Uuid::new_v4()),
            reference_type: Some("business_upgrade".to_string()),
            reference_id: Some(req.business_id),
        },
    )
    .await?;

    // Создаём запись об улучшении
    let upgrade_id = Uuid::new_v4();
    let effect_json = serde_json::json!({
        "new_level": new_level,
        "income_per_interval": new_income,
        "expenses_per_interval": new_expenses,
        "max_accumulated_income": new_max_accumulated
    });
    sqlx::query(
        "INSERT INTO business_upgrades (id, business_id, type, cost, effect) VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(upgrade_id)
    .bind(req.business_id)
    .bind(&req.upgrade_type)
    .bind(server_cost)
    .bind(effect_json)
    .execute(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    // Обновляем предприятие
    sqlx::query(
        "UPDATE businesses SET level = $1, income_per_interval = $2, expenses_per_interval = $3, efficiency = $4, capacity = $5, max_accumulated_income = $6, updated_at = now() WHERE id = $7",
    )
    .bind(new_level)
    .bind(new_income)
    .bind(new_expenses)
    .bind(efficiency)
    .bind(capacity)
    .bind(new_max_accumulated)
    .bind(req.business_id)
    .execute(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    tx.commit().await.map_err(AppError::Database)?;

    info!(
        "пользователь {} улучшил предприятие {} до ур. {} за {} CR",
        req.owner_id, req.business_id, new_level, server_cost
    );

    get_business(state, req.business_id, req.owner_id).await
}

/// Расчёт пассивного дохода для всех предприятий (вызывается сервером по расписанию).
pub async fn calculate_passive_income(
    state: &AppState,
) -> Result<Vec<PassiveIncomeResult>, AppError> {
    let now = chrono::Utc::now();
    let mut results: Vec<PassiveIncomeResult> = Vec::new();

    let businesses: Vec<(
        Uuid,
        Uuid,
        String,
        i64,
        i64,
        i64,
        i64,
        Option<chrono::DateTime<chrono::Utc>>,
        chrono::DateTime<chrono::Utc>,
    )> = sqlx::query_as(
        "SELECT id, owner_id, name, income_per_interval, expenses_per_interval, accumulated_income, max_accumulated_income, last_calculated_at, purchased_at FROM businesses WHERE state = 'active'",
    )
    .fetch_all(&state.db)
    .await
    .map_err(|e| AppError::Database(e))?;

    let mut tx = state.db.begin().await.map_err(|e| AppError::Database(e))?;
    let mut capped_notices: Vec<(Uuid, String, i64)> = Vec::new();

    for (
        business_id,
        owner_id,
        biz_name,
        income,
        expenses,
        accumulated,
        max_accumulated,
        last_calculated,
        purchased_at,
    ) in businesses
    {
        let base_time = last_calculated.unwrap_or(purchased_at);
        let hours = now.signed_duration_since(base_time).num_hours().max(0);
        if hours == 0 {
            continue;
        }

        let next_calc = base_time + chrono::Duration::hours(hours);
        if accumulated >= max_accumulated {
            sqlx::query("UPDATE businesses SET last_calculated_at = $1, updated_at = now() WHERE id = $2")
                .bind(next_calc)
                .bind(business_id)
                .execute(&mut *tx)
                .await
                .map_err(AppError::Database)?;
            continue;
        }

        let net_per_hour = income.saturating_sub(expenses).max(0);
        let net_income = net_per_hour.saturating_mul(hours);
        let new_accumulated = accumulated.saturating_add(net_income).min(max_accumulated);

        sqlx::query(
            "UPDATE businesses SET accumulated_income = $1, last_calculated_at = $2, updated_at = now() WHERE id = $3",
        )
        .bind(new_accumulated)
        .bind(next_calc)
        .bind(business_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| AppError::Database(e))?;

        if accumulated < max_accumulated && new_accumulated >= max_accumulated {
            capped_notices.push((owner_id, biz_name, max_accumulated));
        }

        results.push(PassiveIncomeResult {
            business_id,
            owner_id,
            income_accrued: new_accumulated - accumulated,
            accumulated_income: new_accumulated,
        });
    }

    tx.commit().await.map_err(|e| AppError::Database(e))?;

    for (owner_id, biz_name, cap) in capped_notices {
        if let Ok(settings) = crate::services::notifications::get_notification_settings(state, owner_id).await {
            if settings.notifications_system {
                let msg = format!(
                    "Предприятие «{}» накопило максимум ({} CR) — заберите доход, чтобы оно не простаивало.",
                    biz_name, cap
                );
                let _ = crate::services::notifications::create_notification(
                    state,
                    owner_id,
                    "event",
                    "Предприятие заполнено",
                    &msg,
                    None,
                )
                .await;
                let _ = crate::services::notifications::deliver_via_telegram_with_path(
                    state,
                    owner_id,
                    &format!("🏭 {}", msg),
                    "/businesses",
                )
                .await;
            }
        }
    }

    info!(
        "расчёт пассивного дохода выполнен для {} предприятий",
        results.len()
    );

    Ok(results)
}

/// Результат расчёта пассивного дохода.
#[derive(Debug, Serialize)]
pub struct PassiveIncomeResult {
    pub business_id: Uuid,
    pub owner_id: Uuid,
    pub income_accrued: i64,
    pub accumulated_income: i64,
}

/// Востребование накопленного дохода с предприятия.
pub async fn claim_business_income(
    state: &AppState,
    business_id: Uuid,
    owner_id: Uuid,
) -> Result<Business, AppError> {
    let mut tx = state.db.begin().await.map_err(|e| AppError::Database(e))?;

    let accumulated: Option<(i64,)> = sqlx::query_as(
        "SELECT accumulated_income FROM businesses WHERE id = $1 AND owner_id = $2 FOR UPDATE",
    )
    .bind(business_id)
    .bind(owner_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| AppError::Database(e))?;

    let accumulated_cr = match accumulated {
        Some((a,)) => a,
        None => {
            tx.rollback().await.map_err(|e| AppError::Database(e))?;
            return Err(AppError::NotFound(format!(
                "предприятие {} не найдено у пользователя {}",
                business_id, owner_id
            )));
        }
    };

    if accumulated_cr <= 0 {
        return Err(AppError::BadRequest(
            "нет накопленного дохода для востребования".to_string(),
        ));
    }

    credit_in_tx(
        &mut tx,
        CreditRequest {
            user_id: owner_id,
            amount: accumulated_cr,
            description: format!("востребование дохода предприятия {}", business_id),
            idempotency_key: Some(Uuid::new_v4()),
            reference_type: Some("business_income_claim".to_string()),
            reference_id: Some(business_id),
        },
    )
    .await?;

    sqlx::query("UPDATE businesses SET accumulated_income = 0, updated_at = now() WHERE id = $1")
        .bind(business_id)
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)?;

    tx.commit().await.map_err(AppError::Database)?;

    info!(
        "пользователь {} востребовал доход {} CR с предприятия {}",
        owner_id, accumulated_cr, business_id
    );

    get_business(state, business_id, owner_id).await
}

// ---------- HTTP-обработчики ----------

use axum::extract::{Path, State as AxumState};

/// HTTP-запрос на создание предприятия (cost и owner_id от клиента игнорируются).
#[derive(Debug, Deserialize)]
pub struct CreateBusinessHttpRequest {
    #[serde(default)]
    pub owner_id: Option<Uuid>,
    pub r#type: String,
    pub name: String,
    #[serde(default)]
    pub cost: i64,
}

/// HTTP-запрос на улучшение предприятия (cost, owner_id и effect от клиента игнорируются).
#[derive(Debug, Deserialize)]
pub struct UpgradeBusinessHttpRequest {
    #[serde(default)]
    pub business_id: Option<Uuid>,
    #[serde(default)]
    pub owner_id: Option<Uuid>,
    #[serde(default = "default_upgrade_type")]
    pub upgrade_type: String,
    #[serde(default)]
    pub cost: i64,
    #[serde(default)]
    pub effect: serde_json::Value,
}

fn default_upgrade_type() -> String {
    "level".to_string()
}

/// Обработчик GET /businesses/:user_id.
pub async fn list_businesses_handler(
    AxumState(state): AxumState<crate::AppState>,
    Path(user_id): Path<Uuid>,
) -> Result<axum::Json<Vec<Business>>, crate::errors::AppError> {
    let businesses = list_businesses(&state, user_id).await?;
    Ok(axum::Json(businesses))
}

/// Обработчик GET /businesses/:business_id.
pub async fn get_business_handler(
    AxumState(state): AxumState<crate::AppState>,
    Path((business_id, user_id)): Path<(Uuid, Uuid)>,
) -> Result<axum::Json<Business>, crate::errors::AppError> {
    let business = get_business(&state, business_id, user_id).await?;
    Ok(axum::Json(business))
}

/// Обработчик POST /businesses.
pub async fn create_business_handler(
    AxumState(state): AxumState<crate::AppState>,
    headers: axum::http::HeaderMap,
    axum::Json(req): axum::Json<CreateBusinessHttpRequest>,
) -> Result<axum::Json<Business>, crate::errors::AppError> {
    // Владелец — из подписанной сессии (строить можно только себе).
    let owner_id = crate::auth::user_from_header(&state, &headers).await?;
    let business = create_business(
        &state,
        CreateBusinessRequest {
            owner_id,
            r#type: req.r#type,
            name: req.name,
            cost: req.cost,
        },
    )
    .await?;
    crate::services::userstats::bump(&state, owner_id, crate::services::userstats::keys::BUSINESSES_BUILT, 1).await;
    Ok(axum::Json(business))
}

/// Обработчик POST /businesses/:business_id/upgrade.
pub async fn upgrade_business_handler(
    AxumState(state): AxumState<crate::AppState>,
    headers: axum::http::HeaderMap,
    Path(business_id): Path<Uuid>,
    axum::Json(req): axum::Json<UpgradeBusinessHttpRequest>,
) -> Result<axum::Json<Business>, crate::errors::AppError> {
    // Владелец — из подписанной сессии (улучшать чужое предприятие нельзя).
    let owner_id = crate::auth::user_from_header(&state, &headers).await?;
    let business = upgrade_business(
        &state,
        UpgradeBusinessRequest {
            business_id,
            owner_id,
            upgrade_type: req.upgrade_type,
            cost: req.cost,
            effect: req.effect,
        },
    )
    .await?;
    Ok(axum::Json(business))
}

/// Обработчик POST /businesses/:business_id/claim-income.
pub async fn claim_business_income_handler(
    AxumState(state): AxumState<crate::AppState>,
    headers: axum::http::HeaderMap,
    Path((business_id, _path_user)): Path<(Uuid, Uuid)>,
) -> Result<axum::Json<Business>, crate::errors::AppError> {
    // Доход востребует только владелец — из подписанной сессии; user_id из пути игнорируется.
    let user_id = crate::auth::user_from_header(&state, &headers).await?;
    let business = claim_business_income(&state, business_id, user_id).await?;
    Ok(axum::Json(business))
}

/// Серверный расчёт возврата CR при продаже/сносе предприятия:
/// 50% базовой стоимости + 35% вложений в апгрейды + накопленный невыведенный доход.
pub fn business_sell_refund(kind: &str, level: i32, accumulated: i64) -> Result<i64, AppError> {
    let (base_cost, _, _, _) = business_spec(kind)?;
    let capped_lvl = level.clamp(1, MAX_BUSINESS_LEVEL);
    let mut upgrades_paid: i64 = 0;
    for l in 1..capped_lvl {
        upgrades_paid += business_upgrade_cost(kind, l)?;
    }
    let refund = ((base_cost as f64) * 0.50).round() as i64
        + ((upgrades_paid as f64) * 0.35).round() as i64
        + accumulated.max(0);
    Ok(refund.max(1))
}

#[derive(Debug, Serialize)]
pub struct SellBusinessResult {
    pub business_id: Uuid,
    pub refund_cr: i64,
    pub balance_after: i64,
}

/// Обработчик POST /businesses/:business_id/sell — продать/снести своё предприятие за 50% стоимости.
pub async fn sell_business_handler(
    AxumState(state): AxumState<crate::AppState>,
    headers: axum::http::HeaderMap,
    Path(business_id): Path<Uuid>,
) -> Result<axum::Json<SellBusinessResult>, crate::errors::AppError> {
    let owner_id = crate::auth::user_from_header(&state, &headers).await?;
    let mut tx = state.db.begin().await.map_err(AppError::Database)?;

    let row: Option<(String, String, i32, i64)> = sqlx::query_as(
        "SELECT type, name, level, accumulated_income FROM businesses WHERE id = $1 AND owner_id = $2 FOR UPDATE",
    )
    .bind(business_id)
    .bind(owner_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    let (kind, name, level, accumulated) = row.ok_or_else(|| {
        AppError::NotFound(format!("предприятие {} не найдено у тебя", business_id))
    })?;

    let refund = business_sell_refund(&kind, level, accumulated)?;

    let deleted: Option<(Uuid,)> = sqlx::query_as(
        "DELETE FROM businesses WHERE id = $1 AND owner_id = $2 RETURNING id",
    )
    .bind(business_id)
    .bind(owner_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(AppError::Database)?;
    if deleted.is_none() {
        return Err(AppError::BadRequest("предприятие уже продано".to_string()));
    }

    let bal = credit_in_tx(
        &mut tx,
        CreditRequest {
            user_id: owner_id,
            amount: refund,
            description: format!("продажа предприятия «{}» (ур. {})", name, level),
            idempotency_key: Some(Uuid::new_v4()),
            reference_type: Some("business_sell".to_string()),
            reference_id: Some(business_id),
        },
    )
    .await?;

    tx.commit().await.map_err(AppError::Database)?;

    info!(
        "пользователь {} продал предприятие «{}» за {} CR",
        owner_id, name, refund
    );

    Ok(axum::Json(SellBusinessResult {
        business_id,
        refund_cr: refund,
        balance_after: bal.cr,
    }))
}

/// Обработчик POST /admin/businesses/calculate-income (только для админа или сервисного ключа).
pub async fn calculate_passive_income_handler(
    AxumState(state): AxumState<crate::AppState>,
    headers: axum::http::HeaderMap,
) -> Result<axum::Json<Vec<PassiveIncomeResult>>, crate::errors::AppError> {
    if crate::services::balances::require_service_key(&headers).is_err() {
        crate::auth::admin_from_header(&state, &headers).await?;
    }
    let results = calculate_passive_income(&state).await?;
    Ok(axum::Json(results))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_business_linear_balance_no_explosion() {
        let (inc1, exp1, cap1) = business_level_stats("finance", 1).unwrap();
        let (inc15, exp15, cap15) = business_level_stats("finance", MAX_BUSINESS_LEVEL).unwrap();
        let net1 = inc1 - exp1;
        let net15 = inc15 - exp15;
        assert_eq!(net1, 140);
        assert!(net15 > net1 && net15 < 1000, "доход должен расти умеренно: {net15}");
        assert_eq!(cap1, net1 * 10);
        assert_eq!(cap15, net15 * 10);
    }

    #[test]
    fn test_business_upgrade_level_cap() {
        assert!(business_upgrade_cost("shop", MAX_BUSINESS_LEVEL).is_err());
        assert_eq!(business_upgrade_cost("shop", 1).unwrap(), 2600);
    }
}
