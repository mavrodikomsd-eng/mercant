use crate::errors::AppError;
use crate::AppState;
use axum::extract::State;
use axum::Json;
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use std::collections::BTreeMap;
use tracing::warn;
use uuid::Uuid;

/// Тип HMAC-SHA256 с ключом из токена бота.
type HmacSha256 = Hmac<Sha256>;

/// Стартовый капитал нового игрока (CR) — сразу можно торговать.
const STARTING_CAPITAL_CR: i64 = 1500;

/// Числовые Telegram ID администраторов (G8vn8smasl8m, JGstalker).
pub const ADMIN_TELEGRAM_IDS: [i64; 2] = [8026042150, 6119169993];

/// Проверяет, является ли Telegram ID администратором (встроенный список + переменная окружения ADMIN_TELEGRAM_IDS).
pub fn is_admin_telegram_id(telegram_id: i64) -> bool {
    if ADMIN_TELEGRAM_IDS.contains(&telegram_id) {
        return true;
    }
    if let Ok(extra) = std::env::var("ADMIN_TELEGRAM_IDS") {
        return extra
            .split(',')
            .filter_map(|s| s.trim().parse::<i64>().ok())
            .any(|id| id == telegram_id);
    }
    false
}

/// Данные инициализации Telegram Mini App (initData).
#[derive(Debug, Deserialize, Serialize)]
pub struct InitData {
    pub query_id: Option<String>,
    pub user: Option<serde_json::Value>,
    pub chat_type: Option<String>,
    pub chat_instance: Option<String>,
    pub start_param: Option<String>,
    pub can_send_after: Option<String>,
    pub hash: String,
    #[serde(flatten)]
    pub extra: BTreeMap<String, String>,
}

/// Результат проверки initData.
#[derive(Debug)]
pub struct ValidatedInitData {
    pub user_id: i64,
    pub username: Option<String>,
    pub first_name: Option<String>,
    pub language_code: Option<String>,
    pub is_bot: bool,
    /// auth_date из initData — для проверки свежести сессии (0 = не был указан).
    pub auth_date: i64,
}

/// Проверяет подпись initData от Telegram Mini App.
/// Возвращает ошибку, если подпись неверна или данные подделаны.
pub fn validate_init_data(init_data: &str, bot_token: &str) -> Result<ValidatedInitData, AppError> {
    // 1. Создаём секретный ключ: HMAC-SHA256("WebAppData", bot_token)
    let secret_key = compute_secret_key(bot_token);

    // 2. Разбираем initData на пары ключ-значение
    let pairs = parse_init_data(init_data)?;

    // 3. Извлекаем hash
    let received_hash = match pairs.get("hash") {
        Some(h) => h,
        None => {
            return Err(AppError::BadRequest(
                "отсутствует поле hash в initData".to_string(),
            ))
        }
    };

    // 4–5. Формируем строки для проверки и вычисляем ожидаемый hash.
    // Telegram изменил спецификацию: часть клиентов подписывает initData с РАСКОДИРОВАННЫМИ
    // значениями, часть — с encoded. Принимаем оба варианта (проверяем decoded, затем raw).
    let expected_decoded = {
        let mut mac = HmacSha256::new_from_slice(&secret_key)
            .map_err(|e| AppError::Internal(format!("ошибка создания HMAC: {e}")))?;
        mac.update(build_data_check_string(&pairs, true).as_bytes());
        hex::encode(mac.finalize().into_bytes())
    };
    let expected_raw = {
        let mut mac = HmacSha256::new_from_slice(&secret_key)
            .map_err(|e| AppError::Internal(format!("ошибка создания HMAC: {e}")))?;
        mac.update(build_data_check_string(&pairs, false).as_bytes());
        hex::encode(mac.finalize().into_bytes())
    };

    // 6. Сравниваем хеши (постоянное время сравнения)
    if !constant_time_eq(received_hash, &expected_decoded)
        && !constant_time_eq(received_hash, &expected_raw)
    {
        warn!("initData подпись не совпадает");
        return Err(AppError::BadRequest(
            "неверная подпись initData".to_string(),
        ));
    }

    // 7. Извлекаем данные пользователя
    let user_data = match pairs.get("user") {
        Some(u) => u,
        None => {
            return Err(AppError::BadRequest(
                "отсутствуют данные пользователя в initData".to_string(),
            ))
        }
    };

    // Telegram передаёт поле user в URL-кодировке (%7B%22id%22...) — декодируем перед JSON-парсингом.
    let decoded_user = percent_decode(user_data);
    let user: serde_json::Value = serde_json::from_str(&decoded_user).map_err(|_| {
        AppError::BadRequest("некорректный формат поля user в initData".to_string())
    })?;

    let user_id = user.get("id").and_then(|v| v.as_i64()).ok_or_else(|| {
        AppError::BadRequest("отсутствует id пользователя в initData".to_string())
    })?;

    Ok(ValidatedInitData {
        user_id,
        username: user
            .get("username")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        first_name: user
            .get("first_name")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        language_code: user
            .get("language_code")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        is_bot: user
            .get("is_bot")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
        auth_date: pairs
            .get("auth_date")
            .and_then(|v| v.parse::<i64>().ok())
            .unwrap_or(0),
    })
}

/// Декодирует percent-кодировку (%7B → { и т.д.) без внешних зависимостей.
fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
            if let Ok(b) = u8::from_str_radix(hex, 16) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Определяет внутреннего пользователя по заголовку X-Init-Data (свежая подписанная сессия).
/// Возвращает (user_id, telegram_id).
pub async fn user_and_tg_from_header(
    state: &AppState,
    headers: &axum::http::HeaderMap,
) -> Result<(Uuid, i64), AppError> {
    let raw = headers
        .get("X-Init-Data")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| {
            AppError::Unauthorized("нет заголовка X-Init-Data — открой Mini App через Telegram".to_string())
        })?;

    let bot_token = std::env::var("TELEGRAM_BOT_TOKEN").map_err(|_| {
        AppError::Internal("TELEGRAM_BOT_TOKEN не задан".to_string())
    })?;

    let validated = validate_init_data(raw, &bot_token)?;

    // Свежесть: initData живёт 1 час; потом клиент обязан переоткрыть Mini App.
    let now = chrono::Utc::now().timestamp();
    if validated.auth_date == 0 || now - validated.auth_date > 3600 {
        return Err(AppError::Unauthorized(
            "сессия устарела — закрой и заново открой Mini App".to_string(),
        ));
    }

    let user_id = register_or_update_user(state, &validated).await?;
    Ok((user_id, validated.user_id))
}

/// Определяет внутреннего пользователя по заголовку X-Init-Data (свежая подписанная сессия).
/// Используется деньгами-эндпоинтами (казино): идентификатор игрока берётся ТОЛЬКО из подписи,
/// никогда из тела запроса — подделать его нельзя.
pub async fn user_from_header(
    state: &AppState,
    headers: &axum::http::HeaderMap,
) -> Result<Uuid, AppError> {
    let (user_id, _) = user_and_tg_from_header(state, headers).await?;
    Ok(user_id)
}

/// Проверяет, что запрос пришёл от администратора (строго по числовому telegram_id из подписанной X-Init-Data).
pub async fn admin_from_header(
    state: &AppState,
    headers: &axum::http::HeaderMap,
) -> Result<(Uuid, i64), AppError> {
    let (user_id, tg_id) = user_and_tg_from_header(state, headers).await?;
    if !is_admin_telegram_id(tg_id) {
        return Err(AppError::Unauthorized(
            "доступ разрешён только администраторам".to_string(),
        ));
    }
    Ok((user_id, tg_id))
}

/// Вычисляет секретный ключ для проверки initData: HMAC-SHA256("WebAppData", bot_token).
fn compute_secret_key(bot_token: &str) -> Vec<u8> {
    let mut mac =
        HmacSha256::new_from_slice(b"WebAppData").expect("HMAC-SHA256 с ключом WebAppData");
    mac.update(bot_token.as_bytes());
    mac.finalize().into_bytes().to_vec()
}

/// Разбирает строку initData на пары ключ-значение.
fn parse_init_data(init_data: &str) -> Result<BTreeMap<String, String>, AppError> {
    let mut result = BTreeMap::new();
    for part in init_data.split('&') {
        if let Some((key, value)) = part.split_once('=') {
            result.insert(key.to_string(), value.to_string());
        }
    }
    Ok(result)
}

/// Формирует строку для проверки: все пары кроме hash, отсортированные по ключу.
/// decode_values=true — значения раскодируются (новое поведение подписи Telegram),
/// decode_values=false — значения остаются как есть (классическое поведение).
fn build_data_check_string(pairs: &BTreeMap<String, String>, decode_values: bool) -> String {
    let mut parts: Vec<String> = Vec::new();
    for (key, value) in pairs {
        if key != "hash" {
            if decode_values {
                parts.push(format!("{}={}", key, percent_decode(value)));
            } else {
                parts.push(format!("{}={}", key, value));
            }
        }
    }
    parts.join("\n")
}

/// Сравнивает две строки за постоянное время (защита от timing-атак).
fn constant_time_eq(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut result = 0u8;
    for (x, y) in a.bytes().zip(b.bytes()) {
        result |= x ^ y;
    }
    result == 0
}

/// Регистрирует или обновляет пользователя в базе данных на основе валидных initData.
/// Возвращает внутренний UUID пользователя.
pub async fn register_or_update_user(
    state: &AppState,
    validated: &ValidatedInitData,
) -> Result<Uuid, AppError> {
    // Проверяем, существует ли пользователь с таким telegram_id
    let existing: Option<(Uuid, bool, Option<String>)> =
        sqlx::query_as("SELECT id, is_banned, ban_reason FROM users WHERE telegram_id = $1")
            .bind(validated.user_id)
            .fetch_optional(&state.db)
            .await
            .map_err(|e| AppError::Database(e))?;

    let mut newly_created = false;
    let user_id: Uuid = match existing {
        Some((user_id, is_banned, ban_reason)) => {
            if is_banned && !is_admin_telegram_id(validated.user_id) {
                let reason = ban_reason
                    .filter(|r| !r.trim().is_empty())
                    .map(|r| format!(": {}", r))
                    .unwrap_or_default();
                return Err(AppError::Unauthorized(format!(
                    "аккаунт заблокирован{}",
                    reason
                )));
            }
            // Обновляем данные профиля, если они изменились
            sqlx::query(
                "UPDATE users SET username = $2, first_name = $3, language_code = $4, is_bot = $5, updated_at = now() WHERE id = $1",
            )
            .bind(user_id)
            .bind(&validated.username)
            .bind(&validated.first_name)
            .bind(&validated.language_code)
            .bind(validated.is_bot)
            .execute(&state.db)
            .await
            .map_err(|e| AppError::Database(e))?;
            user_id
        }
        None => {
            // Создаём нового пользователя
            newly_created = true;
            let user_id = Uuid::new_v4();
            sqlx::query(
                "INSERT INTO users (id, telegram_id, username, first_name, language_code, is_bot) VALUES ($1, $2, $3, $4, $5, $6)",
            )
            .bind(user_id)
            .bind(validated.user_id)
            .bind(&validated.username)
            .bind(&validated.first_name)
            .bind(&validated.language_code)
            .bind(validated.is_bot)
            .execute(&state.db)
            .await
            .map_err(|e| AppError::Database(e))?;
            user_id
        }
    };

    // Защитная сетка: у любого пользователя профиль и баланс должны существовать
    // всегда (например, если их удалили при чистке данных).
    sqlx::query("INSERT INTO user_profiles (user_id, level, xp, rep) SELECT $1, 1, 0, 0 WHERE NOT EXISTS (SELECT 1 FROM user_profiles WHERE user_id = $1)")
        .bind(user_id)
        .execute(&state.db)
        .await
        .map_err(|e| AppError::Database(e))?;

    sqlx::query("INSERT INTO balances (user_id, cr) SELECT $1, 0 WHERE NOT EXISTS (SELECT 1 FROM balances WHERE user_id = $1)")
        .bind(user_id)
        .execute(&state.db)
        .await
        .map_err(|e| AppError::Database(e))?;

    // Стартовый капитал новичку: 1500 CR один раз (только что созданному пользователю)
    if newly_created {
        crate::services::balances::credit_balance(
            state,
            crate::services::balances::CreditRequest {
                user_id,
                amount: STARTING_CAPITAL_CR,
                description: "Стартовый капитал новичка".to_string(),
                idempotency_key: Some(Uuid::new_v4()),
                reference_type: Some("starting_capital".to_string()),
                reference_id: Some(user_id),
            },
        )
        .await?;
    }

    Ok(user_id)
}

/// HTTP-запрос на проверку initData.
#[derive(Debug, serde::Deserialize)]
pub struct InitDataRequest {
    pub init_data: String,
}

/// HTTP-ответ на проверку initData.
#[derive(Debug, serde::Serialize)]
pub struct InitDataResponse {
    pub user_id: i64,
    pub internal_user_id: uuid::Uuid,
    pub username: Option<String>,
    pub first_name: Option<String>,
    pub language_code: Option<String>,
    pub is_bot: bool,
    /// Часы в игре (накопленное присутствие).
    pub hours_in_game: f64,
    /// Premium активен.
    pub is_premium: bool,
    /// Уровень = 1 + xp / XP_PER_LEVEL.
    pub level: i32,
    /// XP внутри текущего уровня.
    pub xp: i64,
    /// XP до следующего уровня.
    pub xp_to_next: i64,
    pub rep: i64,
    /// Пользователь — администратор (по числовому telegram_id).
    pub is_admin: bool,
}

/// Обработчик POST /auth/initdata.
/// Проверяет подпись initData от Telegram Mini App и регистрирует/обновляет пользователя.
pub async fn initdata_handler(
    State(state): State<crate::AppState>,
    Json(payload): axum::Json<InitDataRequest>,
) -> Result<axum::Json<InitDataResponse>, crate::errors::AppError> {
    let bot_token = std::env::var("TELEGRAM_BOT_TOKEN").map_err(|_| {
        crate::errors::AppError::Internal("TELEGRAM_BOT_TOKEN не задан".to_string())
    })?;

    let validated = validate_init_data(&payload.init_data, &bot_token)?;
    let internal_user_id = register_or_update_user(&state, &validated).await?;
    let hours_in_game = presence_tick(&state, internal_user_id).await?;

    // Уровень считается из накопленного XP: уровень = 1 + xp / XP_PER_LEVEL
    let prof: (i64, i64, Option<chrono::DateTime<chrono::Utc>>) =
        sqlx::query_as("SELECT COALESCE(xp, 0), COALESCE(rep, 0), premium_until FROM user_profiles WHERE user_id = $1")
            .bind(internal_user_id)
            .fetch_optional(&state.db)
            .await
            .map_err(|e| crate::errors::AppError::Database(e))?
            .unwrap_or((0, 0, None));
    let (xp_total, rep, premium_until) = prof;
    let level = (1 + xp_total / crate::services::profile::XP_PER_LEVEL) as i32;
    let xp_in_level = xp_total % crate::services::profile::XP_PER_LEVEL;

    Ok(axum::Json(InitDataResponse {
        user_id: validated.user_id,
        internal_user_id,
        username: validated.username,
        first_name: validated.first_name,
        language_code: validated.language_code,
        is_bot: validated.is_bot,
        hours_in_game,
        is_premium: matches!(&premium_until, Some(t) if *t > chrono::Utc::now()),
        level,
        xp: xp_in_level,
        xp_to_next: crate::services::profile::XP_PER_LEVEL,
        rep,
        is_admin: is_admin_telegram_id(validated.user_id),
    }))
}

/// Запрос пинга присутствия (тело игнорируется, личность — из X-Init-Data).
#[derive(Debug, serde::Deserialize)]
pub struct PresenceRequest {}

/// Ответ пинга присутствия: суммарные часы в игре.
#[derive(Debug, serde::Serialize)]
pub struct PresenceResponse {
    pub hours_in_game: f64,
}

/// Обработчик POST /presence — фронт пингует раз в минуту, сервер копит время в игре.
pub async fn presence_handler(
    State(state): State<crate::AppState>,
    headers: axum::http::HeaderMap,
    Json(_payload): axum::Json<PresenceRequest>,
) -> Result<axum::Json<PresenceResponse>, crate::errors::AppError> {
    let user_id = user_from_header(&state, &headers).await?;
    let hours_in_game = presence_tick(&state, user_id).await?;
    Ok(axum::Json(PresenceResponse { hours_in_game }))
}

/// Пинг присутствия: за один пинг учитывается не больше 600 секунд (простой не раздувает счётчик),
/// возвращает суммарные часы в игре.
async fn presence_tick(state: &crate::AppState, user_id: Uuid) -> Result<f64, crate::errors::AppError> {
    let row: (i64,) = sqlx::query_as(
        "UPDATE users SET \
           total_seconds = total_seconds + LEAST(600, GREATEST(0, \
             COALESCE(EXTRACT(EPOCH FROM (now() - last_seen_at))::BIGINT, 0))), \
           last_seen_at = now() \
         WHERE id = $1 RETURNING total_seconds",
    )
    .bind(user_id)
    .fetch_one(&state.db)
    .await
    .map_err(|e| crate::errors::AppError::Database(e))?;
    Ok(row.0 as f64 / 3600.0)
}

/// Запрос баланса по telegram_id.
#[derive(Debug, serde::Deserialize)]
pub struct BalanceByTelegramRequest {
    pub telegram_id: i64,
}

/// Ответ с балансом для бота.
#[derive(Debug, serde::Serialize)]
pub struct BalanceByTelegramResponse {
    pub cr: i64,
}

/// Запрос инвентаря по telegram_id.
#[derive(Debug, serde::Deserialize)]
pub struct InventoryByTelegramRequest {
    pub telegram_id: i64,
}

/// Предмет в инвентаре для бота.
#[derive(Debug, serde::Serialize)]
pub struct InventoryItemResponse {
    pub id: String,
    pub name: String,
    pub rarity: String,
}

/// Ответ с инвентарем для бота.
#[derive(Debug, serde::Serialize)]
pub struct InventoryByTelegramResponse {
    pub items: Vec<InventoryItemResponse>,
}

/// Запрос профиля по telegram_id.
#[derive(Debug, serde::Deserialize)]
pub struct ProfileByTelegramRequest {
    pub telegram_id: i64,
}

/// Ответ с профилем для бота.
#[derive(Debug, serde::Serialize)]
pub struct ProfileByTelegramResponse {
    pub level: i32,
    pub xp: i64,
    pub rep: i64,
}

/// Запись таблицы лидеров.
#[derive(Debug, serde::Serialize)]
pub struct LeaderboardEntryResponse {
    pub username: Option<String>,
    pub cr: i64,
    pub level: i32,
    /// Часы в игре.
    pub hours_in_game: f64,
    /// Premium активен (корона в топе).
    pub is_premium: bool,
}

/// Обработчик GET /auth/balance-by-telegram.
pub async fn balance_by_telegram_handler(
    State(state): State<crate::AppState>,
    axum::extract::Query(req): axum::extract::Query<BalanceByTelegramRequest>,
) -> Result<axum::Json<BalanceByTelegramResponse>, crate::errors::AppError> {
    let user_id: uuid::Uuid = sqlx::query_scalar("SELECT id FROM users WHERE telegram_id = $1")
        .bind(req.telegram_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| crate::errors::AppError::Database(e))?
        .ok_or_else(|| {
            crate::errors::AppError::NotFound(format!(
                "пользователь с telegram_id {} не найден",
                req.telegram_id
            ))
        })?;

    let bal = crate::services::balances::get_balance(&state, user_id).await?;
    Ok(axum::Json(BalanceByTelegramResponse { cr: bal.cr }))
}

/// Обработчик GET /auth/inventory-by-telegram.
pub async fn inventory_by_telegram_handler(
    State(state): State<crate::AppState>,
    axum::extract::Query(req): axum::extract::Query<InventoryByTelegramRequest>,
) -> Result<axum::Json<InventoryByTelegramResponse>, crate::errors::AppError> {
    let user_id: uuid::Uuid = sqlx::query_scalar("SELECT id FROM users WHERE telegram_id = $1")
        .bind(req.telegram_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| crate::errors::AppError::Database(e))?
        .ok_or_else(|| {
            crate::errors::AppError::NotFound(format!(
                "пользователь с telegram_id {} не найден",
                req.telegram_id
            ))
        })?;

    let inventory = crate::services::items::get_inventory(&state, user_id, 50, 0).await?;
    let items: Vec<InventoryItemResponse> = inventory
        .into_iter()
        .map(|item| InventoryItemResponse {
            id: item.id.to_string(),
            name: item.item_name,
            rarity: item.item_rarity,
        })
        .collect();

    Ok(axum::Json(InventoryByTelegramResponse { items }))
}

/// Обработчик GET /auth/profile-by-telegram.
pub async fn profile_by_telegram_handler(
    State(state): State<crate::AppState>,
    axum::extract::Query(req): axum::extract::Query<ProfileByTelegramRequest>,
) -> Result<axum::Json<ProfileByTelegramResponse>, crate::errors::AppError> {
    let user_id: uuid::Uuid = sqlx::query_scalar("SELECT id FROM users WHERE telegram_id = $1")
        .bind(req.telegram_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| crate::errors::AppError::Database(e))?
        .ok_or_else(|| {
            crate::errors::AppError::NotFound(format!(
                "пользователь с telegram_id {} не найден",
                req.telegram_id
            ))
        })?;

    let profile: (i32, i64, i64) =
        sqlx::query_as("SELECT level, xp, rep FROM user_profiles WHERE user_id = $1")
            .bind(user_id)
            .fetch_optional(&state.db)
            .await
            .map_err(|e| crate::errors::AppError::Database(e))?
            .ok_or_else(|| {
                crate::errors::AppError::NotFound(format!(
                    "профиль пользователя {} не найден",
                    req.telegram_id
                ))
            })?;

    let (level, xp, rep) = profile;

    Ok(axum::Json(ProfileByTelegramResponse { level, xp, rep }))
}

/// Запрос сбора стрика входов по telegram_id (для Telegram-бота).
#[derive(Debug, serde::Deserialize)]
pub struct StreakByTelegramRequest {
    pub telegram_id: i64,
}

/// Ответ сбора стрика для бота.
#[derive(Debug, serde::Serialize)]
pub struct StreakByTelegramResponse {
    pub streak: i32,
    pub reward_cr: i64,
}

/// Обработчик POST /auth/streak-by-telegram.
/// Позволяет собрать награду за сегодняшний вход напрямую из чата с ботом.
pub async fn streak_by_telegram_handler(
    State(state): State<crate::AppState>,
    axum::extract::Query(req): axum::extract::Query<StreakByTelegramRequest>,
) -> Result<axum::Json<StreakByTelegramResponse>, crate::errors::AppError> {
    let user_id: uuid::Uuid = sqlx::query_scalar("SELECT id FROM users WHERE telegram_id = $1")
        .bind(req.telegram_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| crate::errors::AppError::Database(e))?
        .ok_or_else(|| {
            crate::errors::AppError::NotFound(format!(
                "пользователь с telegram_id {} не найден",
                req.telegram_id
            ))
        })?;

    let (streak, last): (i32, Option<chrono::DateTime<chrono::Utc>>) =
        sqlx::query_as("SELECT streak_days, last_streak_at FROM user_profiles WHERE user_id = $1")
            .bind(user_id)
            .fetch_optional(&state.db)
            .await
            .map_err(|e| crate::errors::AppError::Database(e))?
            .unwrap_or((0, None));

    let today = chrono::Utc::now().date_naive();
    if matches!(&last, Some(t) if t.date_naive() == today) {
        return Err(crate::errors::AppError::BadRequest(
            "награда за сегодня уже получена — заходи завтра".to_string(),
        ));
    }

    let new_streak = if matches!(&last, Some(t) if t.date_naive() == today - chrono::Duration::days(1)) {
        streak + 1
    } else {
        1
    };
    let reward = crate::services::rewards::streak_reward_for_day(new_streak);

    sqlx::query("UPDATE user_profiles SET streak_days = $2, last_streak_at = now() WHERE user_id = $1")
        .bind(user_id)
        .bind(new_streak)
        .execute(&state.db)
        .await
        .map_err(|e| crate::errors::AppError::Database(e))?;

    use crate::services::balances::credit_balance;
    credit_balance(
        &state,
        crate::services::balances::CreditRequest {
            user_id,
            amount: reward,
            description: format!("Награда за вход: день {} стрика", new_streak),
            idempotency_key: Some(uuid::Uuid::new_v4()),
            reference_type: Some("streak_reward".to_string()),
            reference_id: None,
        },
    )
    .await?;

    Ok(axum::Json(StreakByTelegramResponse {
        streak: new_streak,
        reward_cr: reward,
    }))
}

/// Прогресс одной коллекции для бота.
#[derive(Debug, serde::Serialize)]
pub struct CollectionProgressResponse {
    pub collection_id: String,
    pub name: String,
    pub items_collected: i32,
    pub items_total: i32,
    pub is_completed: bool,
    pub reward_claimed: bool,
    pub reward_cr: i64,
}

/// Запрос коллекций по telegram_id (для бота).
#[derive(Debug, serde::Deserialize)]
pub struct CollectionsByTelegramRequest {
    pub telegram_id: i64,
}

/// Ответ со списком коллекций и прогрессом сбора.
#[derive(Debug, serde::Serialize)]
pub struct CollectionsByTelegramResponse {
    pub collections: Vec<CollectionProgressResponse>,
}

/// Обработчик GET /auth/collections-by-telegram.
pub async fn collections_by_telegram_handler(
    State(state): State<crate::AppState>,
    axum::extract::Query(req): axum::extract::Query<CollectionsByTelegramRequest>,
) -> Result<axum::Json<CollectionsByTelegramResponse>, crate::errors::AppError> {
    let user_id: uuid::Uuid = sqlx::query_scalar("SELECT id FROM users WHERE telegram_id = $1")
        .bind(req.telegram_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| crate::errors::AppError::Database(e))?
        .ok_or_else(|| {
            crate::errors::AppError::NotFound(format!(
                "пользователь с telegram_id {} не найден",
                req.telegram_id
            ))
        })?;

    let rows: Vec<(uuid::Uuid, String, i32, i32, bool, bool, i64)> = sqlx::query_as(
        "SELECT c.id, c.name, uc.items_collected, uc.items_total, uc.is_completed, uc.reward_claimed, c.reward_cr \
         FROM user_collections uc \
         JOIN collections c ON c.id = uc.collection_id \
         WHERE uc.user_id = $1 \
         ORDER BY c.sort_order",
    )
    .bind(user_id)
    .fetch_all(&state.db)
    .await
    .map_err(|e| crate::errors::AppError::Database(e))?;

    let collections = rows
        .into_iter()
        .map(
            |(id, name, collected, total, completed, claimed, reward_cr)| {
                CollectionProgressResponse {
                    collection_id: id.to_string(),
                    name,
                    items_collected: collected,
                    items_total: total,
                    is_completed: completed,
                    reward_claimed: claimed,
                    reward_cr,
                }
            },
        )
        .collect();

    Ok(axum::Json(CollectionsByTelegramResponse { collections }))
}

/// Обработчик GET /auth/leaderboard.
pub async fn leaderboard_handler(
    State(state): State<crate::AppState>,
) -> Result<axum::Json<Vec<LeaderboardEntryResponse>>, crate::errors::AppError> {
    let rows: Vec<(Option<String>, i64, i32, f64, bool)> = sqlx::query_as(
        "SELECT u.username, b.cr, (1 + p.xp / $1)::INTEGER AS level, u.total_seconds::DOUBLE PRECISION / 3600.0, (p.premium_until IS NOT NULL AND p.premium_until > now()) AS is_premium \
         FROM balances b \
         JOIN users u ON b.user_id = u.id \
         JOIN user_profiles p ON p.user_id = b.user_id \
         WHERE u.is_bot = false AND u.is_banned = false \
         ORDER BY b.cr DESC LIMIT 10",
    )
    .bind(crate::services::profile::XP_PER_LEVEL)
    .fetch_all(&state.db)
    .await
    .map_err(|e| crate::errors::AppError::Database(e))?;

    let entries: Vec<LeaderboardEntryResponse> = rows
        .into_iter()
        .map(|(username, cr, level, hours_in_game, is_premium)| LeaderboardEntryResponse {
            username,
            cr,
            level,
            hours_in_game,
            is_premium,
        })
        .collect();

    Ok(axum::Json(entries))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_constant_time_eq_same() {
        assert!(constant_time_eq("abc123", "abc123"));
    }

    #[test]
    fn test_constant_time_eq_different() {
        assert!(!constant_time_eq("abc123", "abc124"));
    }

    #[test]
    fn test_constant_time_eq_different_length() {
        assert!(!constant_time_eq("abc", "abcd"));
    }

    #[test]
    fn test_parse_init_data() {
        let data = "query_id=ABC&user=%7B%22id%22%3A123%7D&hash=abcdef";
        let pairs = parse_init_data(data).unwrap();
        assert_eq!(pairs.get("query_id"), Some(&"ABC".to_string()));
        assert_eq!(pairs.get("hash"), Some(&"abcdef".to_string()));
    }

    #[test]
    fn test_build_data_check_string() {
        let mut pairs = BTreeMap::new();
        pairs.insert("hash".to_string(), "abc".to_string());
        pairs.insert("b".to_string(), "2".to_string());
        pairs.insert("a".to_string(), "1".to_string());
        let result = build_data_check_string(&pairs, false);
        assert_eq!(result, "a=1\nb=2");
        let result_decoded = build_data_check_string(&pairs, true);
        assert_eq!(result_decoded, "a=1\nb=2");
    }
}
