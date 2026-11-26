//! Счётчики действий игрока — топливо для достижений.
//! Каждое значимое действие в игре инкрементирует счётчик атомарно.

use crate::AppState;
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, FromRow)]
pub struct UserStat {
    pub key: String,
    pub value: i64,
}

/// Ключи счётчиков (единый источник правды).
pub mod keys {
    pub const MARKETPLACE_PURCHASES: &str = "marketplace_purchases";
    pub const MARKETPLACE_SALES: &str = "marketplace_sales";
    pub const NPC_PURCHASES: &str = "npc_purchases";
    pub const NPC_SALES: &str = "npc_sales";
    pub const TRADES_ACCEPTED: &str = "trades_accepted";
    pub const BUSINESSES_BUILT: &str = "businesses_built";
    pub const CASES_OPENED: &str = "cases_opened";
    pub const DAILY_DROPS: &str = "daily_drops";
    pub const ITEMS_ACQUIRED: &str = "items_acquired";
}

/// Атомарный инкремент счётчика (создаёт строку если нет).
pub async fn bump(state: &AppState, user_id: Uuid, key: &str, delta: i64) {
    let _ = sqlx::query(
        "INSERT INTO user_stats (user_id, key, value) VALUES ($1, $2, $3) \
         ON CONFLICT (user_id, key) DO UPDATE SET value = user_stats.value + $3",
    )
    .bind(user_id)
    .bind(key)
    .bind(delta)
    .execute(&state.db)
    .await;
}

/// Получить значение счётчика (0 если нет).
pub async fn get_stat(state: &AppState, user_id: Uuid, key: &str) -> i64 {
    let v: Option<i64> =
        sqlx::query_scalar("SELECT value FROM user_stats WHERE user_id = $1 AND key = $2")
            .bind(user_id)
            .bind(key)
            .fetch_optional(&state.db)
            .await
            .unwrap_or(None);
    v.unwrap_or(0)
}

/// Все счётчики юзера одним запросом.
pub async fn get_all_stats(state: &AppState, user_id: Uuid) -> Vec<UserStat> {
    sqlx::query_as::<_, UserStat>(
        "SELECT key, value FROM user_stats WHERE user_id = $1 ORDER BY key",
    )
    .bind(user_id)
    .fetch_all(&state.db)
    .await
    .unwrap_or_default()
}
