pub mod app;
pub mod auth;
pub mod config;
pub mod db;
pub mod errors;
pub mod logging;
pub mod services;

use crate::config::Config;
use crate::db::DbPool;

/// Общее состояние приложения, передаваемое в обработчики Axum.
/// Является единственным источником доступа к БД и конфигу для всех сервисов.
#[derive(Clone)]
pub struct AppState {
    pub db: DbPool,
    pub config: Config,
}
