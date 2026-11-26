use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;
use tracing::error;

/// Ошибки приложения. Все ошибки, возвращаемые клиенту, проходят через этот тип.
#[derive(Debug)]
pub enum AppError {
    /// Ресурс не найден (404)
    NotFound(String),
    /// Неверный запрос от клиента (400)
    BadRequest(String),
    /// Требуется авторизация / сессия устарела (401)
    Unauthorized(String),
    /// Внутренняя ошибка сервера (500)
    Internal(String),
    /// Ошибка базы данных (пробрасывается из sqlx)
    Database(sqlx::Error),
}

impl From<sqlx::Error> for AppError {
    fn from(err: sqlx::Error) -> Self {
        AppError::Database(err)
    }
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AppError::NotFound(msg) => write!(f, "not found: {msg}"),
            AppError::BadRequest(msg) => write!(f, "bad request: {msg}"),
            AppError::Internal(msg) => write!(f, "internal: {msg}"),
            AppError::Database(err) => write!(f, "database: {err}"),
            AppError::Unauthorized(msg) => write!(f, "unauthorized: {msg}"),
        }
    }
}

impl std::error::Error for AppError {}

/// Внутренняя деталь ошибки (не уходит клиенту, но сохраняется в error_logs middleware).
#[derive(Clone, Debug)]
pub struct InternalErrorDetail(pub String);

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let mut detail: Option<String> = None;
        let (status, message) = match &self {
            AppError::NotFound(msg) => (StatusCode::NOT_FOUND, msg.clone()),
            AppError::BadRequest(msg) => (StatusCode::BAD_REQUEST, msg.clone()),
            AppError::Unauthorized(msg) => (StatusCode::UNAUTHORIZED, msg.clone()),
            AppError::Internal(msg) => {
                error!("{self}");
                detail = Some(msg.clone());
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "внутренняя ошибка сервера".to_string(),
                )
            }
            AppError::Database(err) => {
                error!("database error: {err}");
                detail = Some(format!("database: {err}"));
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "внутренняя ошибка сервера".to_string(),
                )
            }
        };
        let body = Json(json!({ "error": message }));
        let mut resp = (status, body).into_response();
        if let Some(d) = detail {
            resp.extensions_mut().insert(InternalErrorDetail(d));
        }
        resp
    }
}

/// Тип результата, возвращаемый обработчиками Axum.
pub type AppResult<T> = Result<T, AppError>;
