//! Серверно-авторитетное казино MERCANT.
//! Весь RNG и расчёт выигрышей — только на сервере; клиент лишь анимирует результат.
//! Идентификатор игрока берётся из подписанного заголовка X-Init-Data — подделать его нельзя.
//!
//! Краш: точка краша выбирается до старта раунда, P(краш ≥ x) = (1 - edge) / x.
//! Кэшаут считается от серверного времени started_at — клиент не может ускорить множитель.

use crate::auth;
use crate::errors::AppError;
use crate::AppState;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::Json;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

const GROWTH_RATE: f64 = 0.12; // множитель = e^(0.12·t): ×2 примерно за 5.8 секунды
const HOUSE_EDGE: f64 = 0.10; // P(краш ≥ x) = (1 - edge) / x -> 10% мгновенных крашей на 1.00× и -10% EV на любом множителе
const MIN_BET: i64 = 10;
const MAX_BET: i64 = 5000;
const CASE_COST: i64 = 300;
const ROUND_COOLDOWN_SECS: i32 = 2;
const MAX_CRASH: f64 = 100.0;

#[derive(Debug, Deserialize)]
pub struct CrashStartRequest {
    pub bet: i64,
}

#[derive(Debug, Serialize)]
pub struct CrashStartResult {
    pub round_id: Uuid,
    pub balance_after: i64,
}

#[derive(Debug, Serialize)]
pub struct CrashStatusResult {
    pub crashed: bool,
    pub multiplier: f64,
    pub crash_at: Option<f64>,
    pub balance_after: i64,
}

#[derive(Debug, Serialize)]
pub struct CrashCashoutResult {
    pub won: bool,
    pub multiplier: f64,
    pub crash_at: f64,
    pub payout: i64,
    pub balance_after: i64,
}

#[derive(Debug, Serialize)]
pub struct CaseOpenResult {
    pub kind: String,
    pub cr: Option<i64>,
    pub item_name: Option<String>,
    pub item_rarity: Option<String>,
    pub balance_after: i64,
}

/// Случайное число [0, 1) из PostgreSQL — никакого клиентского или локального RNG.
async fn db_random(state: &AppState) -> Result<f64, AppError> {
    let u: f64 = sqlx::query_scalar("SELECT random()")
        .fetch_one(&state.db)
        .await
        .map_err(AppError::Database)?;
    Ok(u)
}

/// Точка краша: P(краш ≥ x) = (1 - edge) / x, ограничение сверху 100×.
fn pick_crash_point(u: f64) -> f64 {
    let raw = (1.0 - HOUSE_EDGE) / (1.0 - u);
    let capped = raw.min(MAX_CRASH).max(1.0);
    (capped * 100.0).round() / 100.0
}

async fn current_balance(state: &AppState, user_id: Uuid) -> i64 {
    sqlx::query_scalar("SELECT cr FROM balances WHERE user_id = $1")
        .bind(user_id)
        .fetch_one(&state.db)
        .await
        .unwrap_or(0)
}

/// POST /casino/crash/start — списывает ставку, резервирует точку краша.
pub async fn crash_start_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<CrashStartRequest>,
) -> Result<Json<CrashStartResult>, AppError> {
    let user_id = auth::user_from_header(&state, &headers).await?;
    let bet = payload.bet;

    if !(MIN_BET..=MAX_BET).contains(&bet) {
        return Err(AppError::BadRequest(format!(
            "ставка от {} до {} CR",
            MIN_BET, MAX_BET
        )));
    }

    // Один активный краш-раунд на игрока; зависшие раунды, чья точка краша уже прошла, закрываем автоматически.
    let active: Option<(Uuid, f64, chrono::DateTime<Utc>)> = sqlx::query_as(
        "SELECT id, crash_at, started_at FROM casino_rounds WHERE user_id = $1 AND kind = 'crash' AND status = 'active' LIMIT 1",
    )
    .bind(user_id)
    .fetch_optional(&state.db)
    .await
    .map_err(AppError::Database)?;

    if let Some((active_id, active_crash_at, active_started_at)) = active {
        let elapsed_secs = ((Utc::now() - active_started_at).num_milliseconds() as f64) / 1000.0;
        let current_m = (GROWTH_RATE * elapsed_secs.max(0.0)).exp();
        if current_m >= active_crash_at || elapsed_secs > 120.0 {
            sqlx::query(
                "UPDATE casino_rounds SET status = 'lost', multiplier = $1, payout = 0, finished_at = now() WHERE id = $2 AND status = 'active'",
            )
            .bind(active_crash_at)
            .bind(active_id)
            .execute(&state.db)
            .await
            .map_err(AppError::Database)?;
        } else {
            return Err(AppError::BadRequest(
                "уже есть активный раунд — заверши его".to_string(),
            ));
        }
    }

    // Анти-абьюз: не чаще одного раунда в ROUND_COOLDOWN_SECS.
    let recent: Option<(i32,)> = sqlx::query_as(
        "SELECT 1 FROM casino_rounds WHERE user_id = $1 AND kind = 'crash' \
         AND started_at > now() - ($2 * interval '1 second') LIMIT 1",
    )
    .bind(user_id)
    .bind(ROUND_COOLDOWN_SECS)
    .fetch_optional(&state.db)
    .await
    .map_err(AppError::Database)?;
    if recent.is_some() {
        return Err(AppError::BadRequest(
            "слишком часто — подожди пару секунд".to_string(),
        ));
    }

    let mut tx = state.db.begin().await.map_err(AppError::Database)?;

    // Атомарное списание ставки (защита от ухода в минус и гонок).
    let bal: Option<(i64,)> = sqlx::query_as(
        "UPDATE balances SET cr = cr - $1, updated_at = now() WHERE user_id = $2 AND cr >= $1 RETURNING cr",
    )
    .bind(bet)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(AppError::Database)?;
    let (balance_after,) = bal.ok_or_else(|| {
        AppError::BadRequest("недостаточно CR на балансе".to_string())
    })?;

    let u = db_random(&state).await?;
    let crash_at = pick_crash_point(u);

    let round: (Uuid,) = sqlx::query_as(
        "INSERT INTO casino_rounds (user_id, kind, bet, crash_at, status, started_at) \
         VALUES ($1, 'crash', $2, $3, 'active', now()) RETURNING id",
    )
    .bind(user_id)
    .bind(bet)
    .bind(crash_at)
    .fetch_one(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    tx.commit().await.map_err(AppError::Database)?;

    Ok(Json(CrashStartResult {
        round_id: round.0,
        balance_after,
    }))
}

/// GET /casino/crash/:id/status — проверка активного раунда без раскрытия crash_at до взрыва.
pub async fn crash_status_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::extract::Path(round_id): axum::extract::Path<Uuid>,
) -> Result<Json<CrashStatusResult>, AppError> {
    let user_id = auth::user_from_header(&state, &headers).await?;

    let mut tx = state.db.begin().await.map_err(AppError::Database)?;

    let row: Option<(f64, String, chrono::DateTime<Utc>)> = sqlx::query_as(
        "SELECT crash_at, status, started_at FROM casino_rounds \
         WHERE id = $1 AND user_id = $2 AND kind = 'crash' FOR UPDATE",
    )
    .bind(round_id)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    let (crash_at, status, started_at) =
        row.ok_or_else(|| AppError::NotFound("раунд не найден".to_string()))?;

    let elapsed_ms = (Utc::now() - started_at).num_milliseconds().max(0) as f64;
    let multiplier = ((GROWTH_RATE * elapsed_ms / 1000.0).exp() * 100.0).round() / 100.0;

    if status == "lost" {
        tx.commit().await.map_err(AppError::Database)?;
        return Ok(Json(CrashStatusResult {
            crashed: true,
            multiplier: crash_at,
            crash_at: Some(crash_at),
            balance_after: current_balance(&state, user_id).await,
        }));
    }

    if status != "active" {
        tx.commit().await.map_err(AppError::Database)?;
        return Ok(Json(CrashStatusResult {
            crashed: false,
            multiplier,
            crash_at: Some(crash_at),
            balance_after: current_balance(&state, user_id).await,
        }));
    }

    if multiplier >= crash_at {
        sqlx::query(
            "UPDATE casino_rounds SET status = 'lost', multiplier = $1, payout = 0, finished_at = now() WHERE id = $2",
        )
        .bind(crash_at)
        .bind(round_id)
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)?;
        tx.commit().await.map_err(AppError::Database)?;
        return Ok(Json(CrashStatusResult {
            crashed: true,
            multiplier: crash_at,
            crash_at: Some(crash_at),
            balance_after: current_balance(&state, user_id).await,
        }));
    }

    tx.commit().await.map_err(AppError::Database)?;
    Ok(Json(CrashStatusResult {
        crashed: false,
        multiplier,
        crash_at: None,
        balance_after: current_balance(&state, user_id).await,
    }))
}

/// POST /casino/crash/:id/cashout — кэшаут по серверному множителю на момент запроса.
/// Клиентский множитель игнорируется: считаем от started_at, поэтому ускорить нельзя.
pub async fn crash_cashout_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::extract::Path(round_id): axum::extract::Path<Uuid>,
) -> Result<Json<CrashCashoutResult>, AppError> {
    let user_id = auth::user_from_header(&state, &headers).await?;

    let mut tx = state.db.begin().await.map_err(AppError::Database)?;

    let row: Option<(i64, f64, String, chrono::DateTime<Utc>)> = sqlx::query_as(
        "SELECT bet, crash_at, status, started_at FROM casino_rounds \
         WHERE id = $1 AND user_id = $2 FOR UPDATE",
    )
    .bind(round_id)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    let (bet, crash_at, status, started_at) =
        row.ok_or_else(|| AppError::NotFound("раунд не найден".to_string()))?;
    if status != "active" {
        return Err(AppError::BadRequest("раунд уже завершён".to_string()));
    }

    let elapsed_ms = (Utc::now() - started_at).num_milliseconds().max(0) as f64;
    let multiplier = ((GROWTH_RATE * elapsed_ms / 1000.0).exp() * 100.0).round() / 100.0;

    if multiplier >= crash_at {
        // Опоздал: сервер уже посчитал краш.
        sqlx::query(
            "UPDATE casino_rounds SET status = 'lost', multiplier = $1, payout = 0, finished_at = now() WHERE id = $2",
        )
        .bind(crash_at)
        .bind(round_id)
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)?;
        tx.commit().await.map_err(AppError::Database)?;
        return Ok(Json(CrashCashoutResult {
            won: false,
            multiplier: crash_at,
            crash_at,
            payout: 0,
            balance_after: current_balance(&state, user_id).await,
        }));
    }

    if multiplier < 1.02 {
        return Err(AppError::BadRequest(
            "подожди, пока множитель наберёт хотя бы 1.02×".to_string(),
        ));
    }

    let payout = ((bet as f64) * multiplier).floor() as i64;
    let bal: (i64,) = sqlx::query_as(
        "UPDATE balances SET cr = cr + $1, updated_at = now() WHERE user_id = $2 RETURNING cr",
    )
    .bind(payout)
    .bind(user_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    sqlx::query(
        "UPDATE casino_rounds SET status = 'cashout', multiplier = $1, payout = $2, finished_at = now() WHERE id = $3",
    )
    .bind(multiplier)
    .bind(payout)
    .bind(round_id)
    .execute(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    crate::services::balances::maybe_radar_in_tx(
        &mut tx,
        user_id,
        payout,
        bal.0,
        "casino_crash",
        &format!("Краш ×{:.2} (ставка {} CR)", multiplier, bet),
    )
    .await;

    tx.commit().await.map_err(AppError::Database)?;

    Ok(Json(CrashCashoutResult {
        won: true,
        multiplier,
        crash_at,
        payout,
        balance_after: bal.0,
    }))
}

/// POST /casino/case/open — кейс за 300 CR. Награда выбирается сервером до анимации.
pub async fn case_open_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<CaseOpenResult>, AppError> {
    let user_id = auth::user_from_header(&state, &headers).await?;

    let mut tx = state.db.begin().await.map_err(AppError::Database)?;

    let bal: Option<(i64,)> = sqlx::query_as(
        "UPDATE balances SET cr = cr - $1, updated_at = now() WHERE user_id = $2 AND cr >= $1 RETURNING cr",
    )
    .bind(CASE_COST)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(AppError::Database)?;
    let (mut balance_after,) = bal.ok_or_else(|| {
        AppError::BadRequest("недостаточно CR для кейса".to_string())
    })?;

    // Таблица наград, суммарный вес 100. EV ≈ 265 CR (преимущество заведения ~10%).
    let r = db_random(&state).await? * 100.0;
    let mut kind = "cr";
    let mut cr_amount: i64;
    let mut item_name: Option<String> = None;
    let mut item_rarity: Option<String> = None;

    if r < 32.0 {
        cr_amount = 50;
    } else if r < 58.0 {
        cr_amount = 100;
    } else if r < 78.0 {
        cr_amount = 200;
    } else if r < 92.0 {
        cr_amount = 400;
    } else if r < 98.0 {
        cr_amount = 900;
    } else if r < 99.8 {
        cr_amount = 2000;
    } else {
        // Легендарный предмет — падает в инвентарь
        kind = "item";
        cr_amount = 0;
        item_name = Some("Хронограф «Меридиан»".to_string());
        item_rarity = Some("legendary".to_string());
    }

    let payout: i64;
    if kind == "item" {
        let found: Option<(Uuid,)> = sqlx::query_as(
            "SELECT id FROM items WHERE name = $1 AND is_active = true LIMIT 1",
        )
        .bind(item_name.as_deref().unwrap_or(""))
        .fetch_optional(&mut *tx)
        .await
        .map_err(AppError::Database)?;

        match found {
            Some((iid,)) => {
                sqlx::query(
                    "INSERT INTO item_instances (item_id, owner_id, condition, acquired_from) \
                     VALUES ($1, $2, 'new', 'casino')",
                )
                .bind(iid)
                .bind(user_id)
                .execute(&mut *tx)
                .await
                .map_err(AppError::Database)?;
                payout = 0;
            }
            None => {
                // Предмет отсутствует в каталоге — компенсация CR, чтобы кейс не обманул игрока
                cr_amount = 5000;
                item_name = None;
                item_rarity = None;
                kind = "cr";
                sqlx::query(
                    "UPDATE balances SET cr = cr + $1, updated_at = now() WHERE user_id = $2 RETURNING cr",
                )
                .bind(cr_amount)
                .bind(user_id)
                .fetch_one(&mut *tx)
                .await
                .map_err(AppError::Database)?;
                balance_after += cr_amount;
                payout = cr_amount;
            }
        }
    } else {
        sqlx::query(
            "UPDATE balances SET cr = cr + $1, updated_at = now() WHERE user_id = $2 RETURNING cr",
        )
        .bind(cr_amount)
        .bind(user_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(AppError::Database)?;
        balance_after += cr_amount;
        payout = cr_amount;
    }

    sqlx::query(
        "INSERT INTO casino_rounds (user_id, kind, bet, status, payout, finished_at) \
         VALUES ($1, 'case', $2, 'finished', $3, now())",
    )
    .bind(user_id)
    .bind(CASE_COST)
    .bind(payout)
    .execute(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    crate::services::userstats::bump(&state, user_id, crate::services::userstats::keys::CASES_OPENED, 1).await;
    tx.commit().await.map_err(AppError::Database)?;

    Ok(Json(CaseOpenResult {
        kind: kind.to_string(),
        cr: if kind == "cr" { Some(cr_amount) } else { None },
        item_name,
        item_rarity,
        balance_after,
    }))
}

// ---------- Колесо фортуны ----------

/// Сектора колеса: (множитель, вес из 100). EV ≈ 0.91 — преимущество заведения ~9%.
const WHEEL_SEGMENTS: [(f64, f64); 6] = [(0.0, 46.0), (0.5, 20.0), (1.0, 15.0), (2.0, 13.0), (5.0, 4.0), (10.0, 2.0)];

/// Запрос на вращение колеса.
#[derive(Debug, Deserialize)]
pub struct WheelSpinRequest {
    pub bet: i64,
}

/// Результат вращения: сектор выбран сервером до анимации.
#[derive(Debug, Serialize)]
pub struct WheelSpinResult {
    pub multiplier: f64,
    pub payout: i64,
    pub balance_after: i64,
}

fn pick_wheel_segment(r: f64) -> f64 {
    let mut acc = 0.0;
    for (multiplier, weight) in WHEEL_SEGMENTS {
        acc += weight;
        if r < acc {
            return multiplier;
        }
    }
    WHEEL_SEGMENTS[WHEEL_SEGMENTS.len() - 1].0
}

/// Обработчик POST /casino/wheel/spin — мгновенная игра: ставка списывается,
/// сектор выбирается сервером, выплата зачисляется атомарно.
pub async fn wheel_spin_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<WheelSpinRequest>,
) -> Result<Json<WheelSpinResult>, AppError> {
    let user_id = auth::user_from_header(&state, &headers).await?;

    if !(MIN_BET..=MAX_BET).contains(&req.bet) {
        return Err(AppError::BadRequest(format!(
            "ставка должна быть от {} до {} CR",
            MIN_BET, MAX_BET
        )));
    }

    // Анти-спам: не чаще одного вращения в ROUND_COOLDOWN_SECS.
    let recent: Option<(i32,)> = sqlx::query_as(
        "SELECT 1 FROM casino_rounds WHERE user_id = $1 AND kind = 'wheel' \
         AND finished_at > now() - ($2 * interval '1 second') LIMIT 1",
    )
    .bind(user_id)
    .bind(ROUND_COOLDOWN_SECS)
    .fetch_optional(&state.db)
    .await
    .map_err(AppError::Database)?;
    if recent.is_some() {
        return Err(AppError::BadRequest(
            "слишком часто — подожди пару секунд".to_string(),
        ));
    }

    let mut tx = state.db.begin().await.map_err(AppError::Database)?;

    // Списываем ставку атомарно
    let bal: Option<(i64,)> = sqlx::query_as(
        "UPDATE balances SET cr = cr - $1, updated_at = now() WHERE user_id = $2 AND cr >= $1 RETURNING cr",
    )
    .bind(req.bet)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(AppError::Database)?;
    let (mut balance_after,) = bal.ok_or_else(|| AppError::BadRequest("недостаточно CR для ставки".to_string()))?;

    // Сектор решается сервером
    let r = db_random(&state).await? * 100.0;
    let multiplier = pick_wheel_segment(r);
    let payout = ((req.bet as f64) * multiplier) as i64;
    if payout > 0 {
        sqlx::query("UPDATE balances SET cr = cr + $1, updated_at = now() WHERE user_id = $2 RETURNING cr")
            .bind(payout)
            .bind(user_id)
            .execute(&mut *tx)
            .await
            .map_err(AppError::Database)?;
        balance_after += payout;
    }

    sqlx::query(
        "INSERT INTO casino_rounds (user_id, kind, bet, status, multiplier, payout, finished_at) \
         VALUES ($1, 'wheel', $2, 'finished', $3, $4, now())",
    )
    .bind(user_id)
    .bind(req.bet)
    .bind(multiplier)
    .bind(payout)
    .execute(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    tx.commit().await.map_err(AppError::Database)?;

    Ok(Json(WheelSpinResult {
        multiplier,
        payout,
        balance_after,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_crash_instant_bust_probability() {
        // При 10% преимуществе заведения u < 0.10 всегда даёт мгновенный краш на 1.00×
        assert_eq!(pick_crash_point(0.0), 1.0);
        assert_eq!(pick_crash_point(0.09), 1.0);
        assert!(pick_crash_point(0.5) >= 1.79 && pick_crash_point(0.5) <= 1.81);
    }
}
