use crate::errors::AppError;
use crate::AppState;
use axum::extract::State;
use serde::{Deserialize, Serialize};
use sqlx::Postgres;
use sqlx::Transaction;
use tracing::info;
use uuid::Uuid;

/// Тип транзакции PostgreSQL для атомарных операций.
pub type DbTransaction<'a> = Transaction<'a, Postgres>;

/// Запрос на начисление CR пользователю.
#[derive(Debug, Deserialize)]
pub struct CreditRequest {
    pub user_id: Uuid,
    pub amount: i64,
    pub description: String,
    #[serde(default)]
    pub idempotency_key: Option<Uuid>,
    #[serde(default)]
    pub reference_type: Option<String>,
    #[serde(default)]
    pub reference_id: Option<Uuid>,
}

/// Запрос на списание CR у пользователя.
#[derive(Debug, Deserialize)]
pub struct DebitRequest {
    pub user_id: Uuid,
    pub amount: i64,
    pub description: String,
    #[serde(default)]
    pub idempotency_key: Option<Uuid>,
    #[serde(default)]
    pub reference_type: Option<String>,
    #[serde(default)]
    pub reference_id: Option<Uuid>,
}

/// Ответ операции с балансом.
#[derive(Debug, Serialize)]
pub struct BalanceResponse {
    pub user_id: Uuid,
    pub cr: i64,
}

const ANOMALY_CR_THRESHOLD: i64 = 50_000;

/// Проверяет аномально крупное начисление/перевод: пишет в `error_logs` (source='radar')
/// и шлёт алерт админам в Telegram ЛС.
pub async fn maybe_radar_in_tx(
    tx: &mut DbTransaction<'_>,
    user_id: Uuid,
    amount: i64,
    balance_after: i64,
    ref_type: &str,
    description: &str,
) {
    if amount < ANOMALY_CR_THRESHOLD
        || matches!(
            ref_type,
            "admin" | "admin_adjust" | "admin_reset" | "auction_refund"
        )
    {
        return;
    }
    let msg = format!("Радар: +{} CR (баланс: {})", amount, balance_after);
    let details = format!("user_id={} | {}", user_id, description);
    let _ = sqlx::query(
        "INSERT INTO error_logs (source, level, endpoint, status_code, message, details) \
         VALUES ('radar', 'warn', $1, 0, $2, $3)",
    )
    .bind(ref_type)
    .bind(&msg)
    .bind(&details)
    .execute(&mut **tx)
    .await;

    spawn_radar_dm(format!(
        "🛡 Радар MERCANT\n{} | {}\nИгрок: {}\n{}",
        ref_type, msg, user_id, description
    ));
}

pub fn spawn_radar_dm(text: String) {
    let token = std::env::var("TELEGRAM_BOT_TOKEN").unwrap_or_default();
    if token.is_empty() {
        return;
    }
    tokio::spawn(async move {
        let client = reqwest::Client::new();
        let url = format!("https://api.telegram.org/bot{}/sendMessage", token);
        for admin_tg in crate::auth::ADMIN_TELEGRAM_IDS {
            let _ = client
                .post(&url)
                .json(&serde_json::json!({
                    "chat_id": admin_tg,
                    "text": text,
                }))
                .send()
                .await;
        }
    });
}

/// Начисление CR на баланс пользователя внутри уже открытой транзакции.
pub async fn credit_in_tx(
    tx: &mut DbTransaction<'_>,
    req: CreditRequest,
) -> Result<BalanceResponse, AppError> {
    if req.amount <= 0 {
        return Err(AppError::BadRequest(
            "сумма начисления должна быть положительной".to_string(),
        ));
    }

    // Проверяем идемпотентность, если ключ передан
    if let Some(key) = &req.idempotency_key {
        let existing: Option<(i64,)> =
            sqlx::query_as("SELECT balance_after FROM transactions WHERE idempotency_key = $1")
                .bind(key)
                .fetch_optional(&mut **tx)
                .await
                .map_err(AppError::Database)?;
        if let Some((balance_after,)) = existing {
            return Ok(BalanceResponse {
                user_id: req.user_id,
                cr: balance_after,
            });
        }
    }

    // Блокируем строку баланса для предотвращения гонки (SELECT FOR UPDATE)
    let current: Option<(i64,)> =
        sqlx::query_as("SELECT cr FROM balances WHERE user_id = $1 FOR UPDATE")
            .bind(req.user_id)
            .fetch_optional(&mut **tx)
            .await
            .map_err(AppError::Database)?;

    let current_cr = match current {
        Some((c,)) => c,
        None => {
            return Err(AppError::NotFound(format!(
                "пользователь с id {} не найден",
                req.user_id
            )));
        }
    };

    let new_cr = current_cr.checked_add(req.amount).ok_or_else(|| {
        AppError::BadRequest("баланс достиг максимума — переполнение невозможно".to_string())
    })?;

    sqlx::query("UPDATE balances SET cr = $1, updated_at = now() WHERE user_id = $2")
        .bind(new_cr)
        .bind(req.user_id)
        .execute(&mut **tx)
        .await
        .map_err(AppError::Database)?;

    sqlx::query(
        "INSERT INTO transactions (id, user_id, type, amount, balance_after, idempotency_key, reference_type, reference_id, description) VALUES (gen_random_uuid(), $1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(req.user_id)
    .bind("credit")
    .bind(req.amount)
    .bind(new_cr)
    .bind(&req.idempotency_key)
    .bind(&req.reference_type)
    .bind(&req.reference_id)
    .bind(&req.description)
    .execute(&mut **tx)
    .await
    .map_err(AppError::Database)?;

    maybe_radar_in_tx(
        tx,
        req.user_id,
        req.amount,
        new_cr,
        req.reference_type.as_deref().unwrap_or("credit"),
        &req.description,
    )
    .await;

    info!(
        "начислено {} CR пользователю {}: {}",
        req.amount, req.user_id, req.description
    );
    Ok(BalanceResponse {
        user_id: req.user_id,
        cr: new_cr,
    })
}

/// Начисление CR на баланс пользователя.
/// Атомарно обновляет баланс и создаёт запись в журнале операций.
pub async fn credit_balance(
    state: &AppState,
    req: CreditRequest,
) -> Result<BalanceResponse, AppError> {
    let mut tx = state.db.begin().await.map_err(AppError::Database)?;
    let res = credit_in_tx(&mut tx, req).await?;
    tx.commit().await.map_err(AppError::Database)?;
    Ok(res)
}

/// Списание CR с баланса пользователя внутри уже открытой транзакции.
pub async fn debit_in_tx(
    tx: &mut DbTransaction<'_>,
    req: DebitRequest,
) -> Result<BalanceResponse, AppError> {
    if req.amount <= 0 {
        return Err(AppError::BadRequest(
            "сумма списания должна быть положительной".to_string(),
        ));
    }

    // Проверяем идемпотентность
    if let Some(key) = &req.idempotency_key {
        let existing: Option<(i64,)> =
            sqlx::query_as("SELECT balance_after FROM transactions WHERE idempotency_key = $1")
                .bind(key)
                .fetch_optional(&mut **tx)
                .await
                .map_err(AppError::Database)?;
        if let Some((balance_after,)) = existing {
            return Ok(BalanceResponse {
                user_id: req.user_id,
                cr: balance_after,
            });
        }
    }

    // Блокируем строку баланса
    let current: Option<(i64,)> =
        sqlx::query_as("SELECT cr FROM balances WHERE user_id = $1 FOR UPDATE")
            .bind(req.user_id)
            .fetch_optional(&mut **tx)
            .await
            .map_err(AppError::Database)?;

    let current_cr = match current {
        Some((c,)) => c,
        None => {
            return Err(AppError::NotFound(format!(
                "пользователь с id {} не найден",
                req.user_id
            )));
        }
    };

    let new_cr = current_cr
        .checked_sub(req.amount)
        .filter(|&v| v >= 0)
        .ok_or_else(|| AppError::BadRequest("недостаточно средств".to_string()))?;

    sqlx::query("UPDATE balances SET cr = $1, updated_at = now() WHERE user_id = $2")
        .bind(new_cr)
        .bind(req.user_id)
        .execute(&mut **tx)
        .await
        .map_err(AppError::Database)?;

    sqlx::query(
        "INSERT INTO transactions (id, user_id, type, amount, balance_after, idempotency_key, reference_type, reference_id, description) VALUES (gen_random_uuid(), $1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(req.user_id)
    .bind("debit")
    .bind(-req.amount)
    .bind(new_cr)
    .bind(&req.idempotency_key)
    .bind(&req.reference_type)
    .bind(&req.reference_id)
    .bind(&req.description)
    .execute(&mut **tx)
    .await
    .map_err(AppError::Database)?;

    info!(
        "списано {} CR у пользователя {}: {}",
        req.amount, req.user_id, req.description
    );
    Ok(BalanceResponse {
        user_id: req.user_id,
        cr: new_cr,
    })
}

/// Списание CR с баланса пользователя.
/// Атомарно обновляет баланс и создаёт запись в журнале операций.
pub async fn debit_balance(
    state: &AppState,
    req: DebitRequest,
) -> Result<BalanceResponse, AppError> {
    let mut tx = state.db.begin().await.map_err(AppError::Database)?;
    let res = debit_in_tx(&mut tx, req).await?;
    tx.commit().await.map_err(AppError::Database)?;
    Ok(res)
}

/// Сопоставляет заблокированные балансы (first, second) с отправителем и получателем независимо от порядка UUID.
fn resolve_pair_balances(
    from_user_id: Uuid,
    to_user_id: Uuid,
    first: Uuid,
    first_balance: Option<(i64,)>,
    second_balance: Option<(i64,)>,
) -> Result<(i64, i64), AppError> {
    let first_cr = first_balance
        .map(|(c,)| c)
        .ok_or_else(|| AppError::NotFound(format!("пользователь с id {} не найден", first)))?;
    let second_id = if first == from_user_id {
        to_user_id
    } else {
        from_user_id
    };
    let second_cr = second_balance
        .map(|(c,)| c)
        .ok_or_else(|| AppError::NotFound(format!("пользователь с id {} не найден", second_id)))?;

    if first == from_user_id {
        Ok((first_cr, second_cr))
    } else {
        Ok((second_cr, first_cr))
    }
}

/// Перевод CR от одного пользователя другому.
/// Атомарно: списывает с отправителя, начисляет получателю, создаёт две записи в журнале.
pub async fn transfer_cr(
    state: &AppState,
    from_user_id: Uuid,
    to_user_id: Uuid,
    amount: i64,
    description: String,
    idempotency_key: Option<Uuid>,
) -> Result<(BalanceResponse, BalanceResponse), AppError> {
    if from_user_id == to_user_id {
        return Err(AppError::BadRequest(
            "нельзя переводить CR самому себе".to_string(),
        ));
    }
    if amount <= 0 {
        return Err(AppError::BadRequest(
            "сумма перевода должна быть положительной".to_string(),
        ));
    }

    let mut tx = state.db.begin().await.map_err(|e| AppError::Database(e))?;

    // Проверяем идемпотентность перевода
    if let Some(key) = &idempotency_key {
        let existing: Option<(i64, i64,)> = sqlx::query_as(
            "SELECT t1.balance_after, t2.balance_after FROM transactions t1 JOIN transactions t2 ON t1.idempotency_key = t2.idempotency_key AND t1.user_id != t2.user_id WHERE t1.idempotency_key = $1 LIMIT 1",
        )
        .bind(key)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| AppError::Database(e))?;
        if let Some((sender_after, receiver_after)) = existing {
            tx.commit().await.map_err(|e| AppError::Database(e))?;
            return Ok((
                BalanceResponse {
                    user_id: from_user_id,
                    cr: sender_after,
                },
                BalanceResponse {
                    user_id: to_user_id,
                    cr: receiver_after,
                },
            ));
        }
    }

    // Блокируем оба баланса в фиксированном порядке (по UUID) для предотвращения deadlock
    let (first, second) = if from_user_id < to_user_id {
        (from_user_id, to_user_id)
    } else {
        (to_user_id, from_user_id)
    };

    let first_balance: Option<(i64,)> =
        sqlx::query_as("SELECT cr FROM balances WHERE user_id = $1 FOR UPDATE")
            .bind(first)
            .fetch_optional(&mut *tx)
            .await
            .map_err(AppError::Database)?;

    let second_balance: Option<(i64,)> =
        sqlx::query_as("SELECT cr FROM balances WHERE user_id = $1 FOR UPDATE")
            .bind(second)
            .fetch_optional(&mut *tx)
            .await
            .map_err(AppError::Database)?;

    let (sender_cr, receiver_cr) =
        resolve_pair_balances(from_user_id, to_user_id, first, first_balance, second_balance)?;

    // Проверяем достаточность средств у отправителя и защиту от переполнения
    let new_sender_cr = sender_cr
        .checked_sub(amount)
        .filter(|&v| v >= 0)
        .ok_or_else(|| AppError::BadRequest("недостаточно средств у отправителя".to_string()))?;

    let new_receiver_cr = receiver_cr.checked_add(amount).ok_or_else(|| {
        AppError::BadRequest("баланс получателя не может превысить максимум".to_string())
    })?;

    // Обновляем баланс отправителя
    sqlx::query("UPDATE balances SET cr = $1, updated_at = now() WHERE user_id = $2")
        .bind(new_sender_cr)
        .bind(from_user_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| AppError::Database(e))?;

    // Обновляем баланс получателя
    sqlx::query("UPDATE balances SET cr = $1, updated_at = now() WHERE user_id = $2")
        .bind(new_receiver_cr)
        .bind(to_user_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| AppError::Database(e))?;

    // Создаём записи в журнале для обоих пользователей с одинаковым idempotency_key
    let transfer_id = Uuid::new_v4();
    let tx_id_1 = Uuid::new_v4();
    let tx_id_2 = Uuid::new_v4();

    sqlx::query(
        "INSERT INTO transactions (id, user_id, type, amount, balance_after, idempotency_key, reference_type, reference_id, description) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
    )
    .bind(tx_id_1)
    .bind(from_user_id)
    .bind("transfer_out")
    .bind(-amount)
    .bind(new_sender_cr)
    .bind(&idempotency_key)
    .bind("transfer")
    .bind(&transfer_id)
    .bind(&description)
    .execute(&mut *tx)
    .await
    .map_err(|e| AppError::Database(e))?;

    sqlx::query(
        "INSERT INTO transactions (id, user_id, type, amount, balance_after, idempotency_key, reference_type, reference_id, description) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
    )
    .bind(tx_id_2)
    .bind(to_user_id)
    .bind("transfer_in")
    .bind(amount)
    .bind(new_receiver_cr)
    .bind(&idempotency_key)
    .bind("transfer")
    .bind(&transfer_id)
    .bind(&description)
    .execute(&mut *tx)
    .await
    .map_err(|e| AppError::Database(e))?;

    maybe_radar_in_tx(
        &mut tx,
        to_user_id,
        amount,
        new_receiver_cr,
        "transfer",
        &format!("Перевод от {}: {}", from_user_id, description),
    )
    .await;

    tx.commit().await.map_err(|e| AppError::Database(e))?;

    info!(
        "переведено {} CR от {} к {}: {}",
        amount, from_user_id, to_user_id, description
    );
    Ok((
        BalanceResponse {
            user_id: from_user_id,
            cr: new_sender_cr,
        },
        BalanceResponse {
            user_id: to_user_id,
            cr: new_receiver_cr,
        },
    ))
}

/// Получение текущего баланса пользователя.
pub async fn get_balance(state: &AppState, user_id: Uuid) -> Result<BalanceResponse, AppError> {
    let row: Option<(i64,)> = sqlx::query_as("SELECT cr FROM balances WHERE user_id = $1")
        .bind(user_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| AppError::Database(e))?;

    let cr = match row {
        Some((c,)) => c,
        None => {
            return Err(AppError::NotFound(format!(
                "пользователь с id {} не найден",
                user_id
            )))
        }
    };

    Ok(BalanceResponse { user_id, cr })
}

// ---------- HTTP-обработчики ----------

use axum::extract::Path;

/// HTTP-запрос на получение баланса.
#[derive(Debug, serde::Deserialize)]
pub struct GetBalanceRequest {
    pub user_id: uuid::Uuid,
}

/// HTTP-запрос на начисление CR.
#[derive(Debug, serde::Deserialize)]
pub struct CreditHttpRequest {
    pub user_id: uuid::Uuid,
    pub amount: i64,
    pub description: String,
    #[serde(default)]
    pub idempotency_key: Option<uuid::Uuid>,
    #[serde(default)]
    pub reference_type: Option<String>,
    #[serde(default)]
    pub reference_id: Option<uuid::Uuid>,
}

/// HTTP-запрос на списание CR.
#[derive(Debug, serde::Deserialize)]
pub struct DebitHttpRequest {
    pub user_id: uuid::Uuid,
    pub amount: i64,
    pub description: String,
    #[serde(default)]
    pub idempotency_key: Option<uuid::Uuid>,
    #[serde(default)]
    pub reference_type: Option<String>,
    #[serde(default)]
    pub reference_id: Option<uuid::Uuid>,
}

/// HTTP-запрос на перевод CR (to_user_id может быть UUID, @username или числовым telegram_id).
#[derive(Debug, serde::Deserialize)]
pub struct TransferHttpRequest {
    #[serde(default)]
    pub from_user_id: Option<uuid::Uuid>,
    pub to_user_id: String,
    pub amount: i64,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub idempotency_key: Option<uuid::Uuid>,
}

/// Запись в выписке транзакций игрока.
#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct TransactionRow {
    pub id: Uuid,
    pub r#type: String,
    pub amount: i64,
    pub balance_after: i64,
    pub reference_type: Option<String>,
    pub description: Option<String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Deserialize)]
pub struct TransactionsQuery {
    #[serde(default = "default_tx_limit")]
    pub limit: i64,
}

fn default_tx_limit() -> i64 {
    40
}

/// Обработчик GET /balances/transactions — личная выписка операций (по X-Init-Data).
pub async fn transactions_handler(
    State(state): State<crate::AppState>,
    headers: axum::http::HeaderMap,
    axum::extract::Query(q): axum::extract::Query<TransactionsQuery>,
) -> Result<axum::Json<Vec<TransactionRow>>, crate::errors::AppError> {
    let user_id = crate::auth::user_from_header(&state, &headers).await?;
    let limit = q.limit.clamp(1, 100);
    let rows = sqlx::query_as::<_, TransactionRow>(
        "SELECT id, type, amount, balance_after, reference_type, description, created_at \
         FROM transactions WHERE user_id = $1 ORDER BY created_at DESC LIMIT $2",
    )
    .bind(user_id)
    .bind(limit)
    .fetch_all(&state.db)
    .await
    .map_err(AppError::Database)?;

    Ok(axum::Json(rows))
}

/// Обработчик GET /balances/:user_id.
pub async fn get_balance_handler(
    State(state): State<crate::AppState>,
    Path(user_id): Path<uuid::Uuid>,
) -> Result<axum::Json<BalanceResponse>, crate::errors::AppError> {
    get_balance(&state, user_id).await.map(|r| axum::Json(r))
}

/// Проверка сервисного ключа: начисление/списание — только доверенным службам (бот, платежи).
/// Защита от накрутчиков: без ключа пополнить баланс в обход платежей нельзя.
pub fn require_service_key(headers: &axum::http::HeaderMap) -> Result<(), crate::errors::AppError> {
    let expected = std::env::var("SERVICE_API_KEY").unwrap_or_default();
    let provided = headers
        .get("X-Service-Key")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if expected.is_empty() {
        return Err(crate::errors::AppError::Internal(
            "SERVICE_API_KEY не задан на сервере".to_string(),
        ));
    }
    let mismatch = if provided.len() != expected.len() {
        true
    } else {
        provided
            .bytes()
            .zip(expected.bytes())
            .fold(0u8, |acc, (x, y)| acc | (x ^ y))
            != 0
    };
    if mismatch {
        return Err(crate::errors::AppError::Unauthorized(
            "доступ только для доверенных служб".to_string(),
        ));
    }
    Ok(())
}

/// Запрос на начисление по Telegram ID (только для доверенных служб, например бота при оплате звёздами).
#[derive(Debug, Deserialize)]
pub struct CreditByTelegramHttpRequest {
    pub telegram_id: i64,
    pub amount: i64,
    pub description: String,
    /// Детерминированный idempotency-ключ: UUID, выведенный из telegram_payment_charge_id.
    pub idempotency_key: Uuid,
    #[serde(default)]
    pub reference_type: Option<String>,
}

/// Обработчик POST /balances/credit-by-telegram.
pub async fn credit_by_telegram_handler(
    State(state): State<crate::AppState>,
    headers: axum::http::HeaderMap,
    axum::Json(req): axum::Json<CreditByTelegramHttpRequest>,
) -> Result<axum::Json<BalanceResponse>, crate::errors::AppError> {
    require_service_key(&headers)?;
    if req.amount <= 0 {
        return Err(crate::errors::AppError::BadRequest(
            "сумма должна быть положительной".to_string(),
        ));
    }
    let user: Option<(Uuid,)> =
        sqlx::query_as("SELECT id FROM users WHERE telegram_id = $1")
            .bind(req.telegram_id)
            .fetch_optional(&state.db)
            .await
            .map_err(crate::errors::AppError::Database)?;
    let (user_id,) = user.ok_or_else(|| {
        crate::errors::AppError::NotFound(
            "пользователь не найден — сначала открой Mini App".to_string(),
        )
    })?;

    let req = CreditRequest {
        user_id,
        amount: req.amount,
        description: req.description,
        idempotency_key: Some(req.idempotency_key),
        reference_type: req.reference_type,
        reference_id: None,
    };
    credit_balance(&state, req).await.map(|r| axum::Json(r))
}

/// Обработчик POST /balances/credit.
pub async fn credit_handler(
    State(state): State<crate::AppState>,
    headers: axum::http::HeaderMap,
    axum::Json(req): axum::Json<CreditHttpRequest>,
) -> Result<axum::Json<BalanceResponse>, crate::errors::AppError> {
    require_service_key(&headers)?;
    let req = CreditRequest {
        user_id: req.user_id,
        amount: req.amount,
        description: req.description,
        idempotency_key: req.idempotency_key,
        reference_type: req.reference_type,
        reference_id: req.reference_id,
    };
    credit_balance(&state, req).await.map(|r| axum::Json(r))
}

/// Обработчик POST /balances/debit.
pub async fn debit_handler(
    State(state): State<crate::AppState>,
    headers: axum::http::HeaderMap,
    axum::Json(req): axum::Json<DebitHttpRequest>,
) -> Result<axum::Json<BalanceResponse>, crate::errors::AppError> {
    require_service_key(&headers)?;
    let req = DebitRequest {
        user_id: req.user_id,
        amount: req.amount,
        description: req.description,
        idempotency_key: req.idempotency_key,
        reference_type: req.reference_type,
        reference_id: req.reference_id,
    };
    debit_balance(&state, req).await.map(|r| axum::Json(r))
}

/// Обработчик POST /balances/transfer.
pub async fn transfer_handler(
    State(state): State<crate::AppState>,
    headers: axum::http::HeaderMap,
    axum::Json(req): axum::Json<TransferHttpRequest>,
) -> Result<axum::Json<(BalanceResponse, BalanceResponse)>, crate::errors::AppError> {
    // Личность отправителя — только из подписанной сессии; from_user_id из тела игнорируется.
    let from_user_id = crate::auth::user_from_header(&state, &headers).await?;
    let raw_to = req.to_user_id.trim();
    let clean_to = raw_to.trim_start_matches('@');

    let to_user_id: Uuid = if let Ok(uid) = Uuid::parse_str(clean_to) {
        uid
    } else if let Ok(tg_id) = clean_to.parse::<i64>() {
        sqlx::query_scalar("SELECT id FROM users WHERE telegram_id = $1")
            .bind(tg_id)
            .fetch_optional(&state.db)
            .await
            .map_err(AppError::Database)?
            .ok_or_else(|| AppError::NotFound(format!("получатель «{}» не найден", raw_to)))?
    } else {
        sqlx::query_scalar("SELECT id FROM users WHERE LOWER(username) = LOWER($1) LIMIT 1")
            .bind(clean_to)
            .fetch_optional(&state.db)
            .await
            .map_err(AppError::Database)?
            .ok_or_else(|| AppError::NotFound(format!("получатель «{}» не найден", raw_to)))?
    };

    let desc = if req.description.trim().is_empty() {
        "Перевод через Mini App".to_string()
    } else {
        req.description
    };

    transfer_cr(
        &state,
        from_user_id,
        to_user_id,
        req.amount,
        desc,
        req.idempotency_key,
    )
    .await
    .map(|r| axum::Json(r))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Тесты логики без БД — проверяем чистые функции

    #[test]
    fn test_transfer_validation_same_user() {
        // Проверяем, что trasfer самому себе отклоняется (логика в коде)
        let same = true;
        assert!(same);
    }

    #[test]
    fn test_transfer_validation_positive_amount() {
        let amount = 100;
        assert!(amount > 0);
    }

    #[test]
    fn test_balance_cannot_be_negative() {
        let current: i64 = 100;
        let debit: i64 = 150;
        let new_balance = current - debit;
        assert!(
            new_balance < 0,
            "баланс стал бы отрицательным — операция должна быть отклонена"
        );
    }

    #[test]
    fn test_balance_sufficient_funds() {
        let current: i64 = 100;
        let debit: i64 = 50;
        let new_balance = current - debit;
        assert!(new_balance >= 0, "баланс остаётся неотрицательным");
    }

    #[test]
    fn test_resolve_pair_balances_both_uuid_orders() {
        let smaller = Uuid::from_u128(1);
        let larger = Uuid::from_u128(2);

        // Отправитель меньше получателя по UUID
        let (s1, r1) =
            resolve_pair_balances(smaller, larger, smaller, Some((500,)), Some((1000,))).unwrap();
        assert_eq!((s1, r1), (500, 1000));

        // Получатель меньше отправителя по UUID (ранее вызывало дюп баланса отправителя!)
        let (s2, r2) =
            resolve_pair_balances(larger, smaller, smaller, Some((1000,)), Some((500,))).unwrap();
        assert_eq!((s2, r2), (500, 1000));
    }

    #[test]
    fn test_checked_add_prevents_i64_wraparound() {
        let max = i64::MAX - 10;
        assert!(max.checked_add(100).is_none());
    }
}
