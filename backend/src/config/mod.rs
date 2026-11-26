/// Конфигурация приложения, загружаемая из переменных окружения.
/// Все значения имеют безопасные значения по умолчанию для локальной разработки.
#[derive(Debug, Clone)]
pub struct Config {
    pub backend_host: String,
    pub backend_port: u16,
    pub database_url: String,
    pub app_base_url: String,
    pub rust_log: String,
}

impl Config {
    /// Загружает конфигурацию из переменных окружения (и .env, если aanwezig).
    pub fn from_env() -> Result<Self, String> {
        dotenvy::dotenv().ok();

        Ok(Config {
            backend_host: std::env::var("BACKEND_HOST").unwrap_or_else(|_| "0.0.0.0".to_string()),
            backend_port: std::env::var("BACKEND_PORT")
                .unwrap_or_else(|_| "8080".to_string())
                .parse::<u16>()
                .map_err(|e| format!("invalid BACKEND_PORT: {e}"))?,
            database_url: std::env::var("DATABASE_URL")
                .unwrap_or_else(|_| "postgresql://localhost:5432/mercant".to_string()),
            app_base_url: std::env::var("APP_BASE_URL")
                .unwrap_or_else(|_| "http://localhost:8080".to_string()),
            rust_log: std::env::var("RUST_LOG").unwrap_or_else(|_| "info".to_string()),
        })
    }
}
