use sqlx::postgres::PgPoolOptions;
use std::time::Duration;

/// Тип пула соединений PostgreSQL.
pub type DbPool = sqlx::postgres::PgPool;

/// Устанавливает соединение с базой данных PostgreSQL.
pub async fn connect(database_url: &str) -> Result<DbPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(5)
        .min_connections(1)
        .acquire_timeout(Duration::from_secs(3))
        .connect(database_url)
        .await
}
