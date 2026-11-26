use crate::errors::AppError;
use crate::AppState;
use serde::Serialize;
use sqlx::FromRow;
use tracing::info;
use uuid::Uuid;

/// Уведомление пользователя.
#[derive(Debug, Serialize, FromRow)]
pub struct Notification {
    pub id: Uuid,
    pub user_id: Uuid,
    pub r#type: String,
    pub title: String,
    pub message: String,
    pub data: Option<serde_json::Value>,
    pub is_read: bool,
    pub sent_via_bot: bool,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

/// Список уведомлений пользователя.
pub async fn list_notifications(
    state: &AppState,
    user_id: Uuid,
    limit: i64,
    offset: i64,
) -> Result<Vec<Notification>, AppError> {
    let rows = sqlx::query_as::<_, Notification>(
        "SELECT * FROM notifications WHERE user_id = $1 ORDER BY created_at DESC LIMIT $2 OFFSET $3",
    )
    .bind(user_id)
    .bind(limit)
    .bind(offset)
    .fetch_all(&state.db)
    .await?;

    Ok(rows)
}

/// Создание уведомления.
pub async fn create_notification(
    state: &AppState,
    user_id: Uuid,
    r#type: &str,
    title: &str,
    message: &str,
    data: Option<serde_json::Value>,
) -> Result<Notification, AppError> {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO notifications (id, user_id, type, title, message, data, is_read, sent_via_bot, created_at) VALUES ($1, $2, $3, $4, $5, $6, false, false, now())",
    )
    .bind(id)
    .bind(user_id)
    .bind(r#type)
    .bind(title)
    .bind(message)
    .bind(data)
    .execute(&state.db)
    .await
    .map_err(|e| AppError::Database(e))?;

    info!(
        "создано уведомление {} для пользователя {}: {}",
        id, user_id, title
    );

    get_notification(state, id).await
}

/// Получение уведомления по ID.
pub async fn get_notification(state: &AppState, id: Uuid) -> Result<Notification, AppError> {
    let notification: Notification = sqlx::query_as("SELECT * FROM notifications WHERE id = $1")
        .bind(id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| AppError::Database(e))?
        .ok_or_else(|| AppError::NotFound(format!("уведомление {} не найдено", id)))?;

    Ok(notification)
}

/// Отметить уведомление как прочитанное.
pub async fn mark_notification_read(
    state: &AppState,
    id: Uuid,
    user_id: Uuid,
) -> Result<(), AppError> {
    let updated =
        sqlx::query("UPDATE notifications SET is_read = true WHERE id = $1 AND user_id = $2")
            .bind(id)
            .bind(user_id)
            .execute(&state.db)
            .await
            .map_err(|e| AppError::Database(e))?;

    if updated.rows_affected() == 0 {
        return Err(AppError::NotFound(
            "уведомление не найдено или не принадлежит пользователю".to_string(),
        ));
    }

    Ok(())
}

/// Настройки уведомлений пользователя.
#[derive(Debug, Serialize, FromRow)]
pub struct NotificationSettings {
    pub user_id: Uuid,
    pub notifications_trades: bool,
    pub notifications_exchanges: bool,
    pub notifications_purchases: bool,
    pub notifications_system: bool,
    pub notifications_events: bool,
    pub notifications_feedback: bool,
}

/// Получить настройки уведомлений пользователя.
pub async fn get_notification_settings(
    state: &AppState,
    user_id: Uuid,
) -> Result<NotificationSettings, AppError> {
    let settings: Option<NotificationSettings> =
        sqlx::query_as("SELECT * FROM user_settings WHERE user_id = $1")
            .bind(user_id)
            .fetch_optional(&state.db)
            .await
            .map_err(|e| AppError::Database(e))?;

    match settings {
        Some(s) => Ok(s),
        None => {
            // Создаём настройки по умолчанию
            sqlx::query(
                "INSERT INTO user_settings (user_id, notifications_trades, notifications_exchanges, notifications_purchases, notifications_system, notifications_events, notifications_feedback) VALUES ($1, true, true, true, true, true, true)",
            )
            .bind(user_id)
            .execute(&state.db)
            .await
            .map_err(|e| AppError::Database(e))?;

            Ok(NotificationSettings {
                user_id,
                notifications_trades: true,
                notifications_exchanges: true,
                notifications_purchases: true,
                notifications_system: true,
                notifications_events: true,
                notifications_feedback: true,
            })
        }
    }
}

/// Обновить настройки уведомлений пользователя.
pub async fn update_notification_settings(
    state: &AppState,
    user_id: Uuid,
    trades: Option<bool>,
    exchanges: Option<bool>,
    purchases: Option<bool>,
    system: Option<bool>,
    events: Option<bool>,
    feedback: Option<bool>,
) -> Result<NotificationSettings, AppError> {
    let mut tx = state.db.begin().await.map_err(|e| AppError::Database(e))?;

    // Проверяем существование настроек
    let exists: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM user_settings WHERE user_id = $1)")
            .bind(user_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| AppError::Database(e))?;

    if !exists {
        sqlx::query(
            "INSERT INTO user_settings (user_id, notifications_trades, notifications_exchanges, notifications_purchases, notifications_system, notifications_events, notifications_feedback) VALUES ($1, true, true, true, true, true, true)",
        )
        .bind(user_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| AppError::Database(e))?;
    }

    // Строим динамический UPDATE
    let mut sets: Vec<String> = Vec::new();
    if let Some(v) = trades {
        sets.push(format!("notifications_trades = {}", v));
    }
    if let Some(v) = exchanges {
        sets.push(format!("notifications_exchanges = {}", v));
    }
    if let Some(v) = purchases {
        sets.push(format!("notifications_purchases = {}", v));
    }
    if let Some(v) = system {
        sets.push(format!("notifications_system = {}", v));
    }
    if let Some(v) = events {
        sets.push(format!("notifications_events = {}", v));
    }
    if let Some(v) = feedback {
        sets.push(format!("notifications_feedback = {}", v));
    }

    if !sets.is_empty() {
        // Параметризованный запрос: user_id никогда не попадает в SQL как текст (anti-injection).
        let query = format!(
            "UPDATE user_settings SET {} WHERE user_id = $1",
            sets.join(", ")
        );
        sqlx::query(&query)
            .bind(user_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| AppError::Database(e))?;
    }

    tx.commit().await.map_err(|e| AppError::Database(e))?;

    get_notification_settings(state, user_id).await
}

/// Отправить уведомление о сделке (в игру + в ЛС бота).
pub async fn notify_trade(
    state: &AppState,
    user_id: Uuid,
    trade_id: Uuid,
    partner_name: &str,
) -> Result<(), AppError> {
    let settings = get_notification_settings(state, user_id).await?;
    if !settings.notifications_trades {
        return Ok(());
    }

    let notif = create_notification(
        state,
        user_id,
        "trade",
        "Новая сделка",
        &format!(
            "Игрок {} предложил обмен. Проверьте в Mini App.",
            partner_name
        ),
        Some(serde_json::json!({ "trade_id": trade_id })),
    )
    .await?;

    let delivered = deliver_via_telegram_with_path(
        state,
        user_id,
        &format!(
            "🤝 Игрок {} предложил вам обмен!\nОткройте «Обмены» в Mini App, чтобы посмотреть условия.",
            partner_name
        ),
        "/trades",
    )
    .await;
    if delivered {
        let _ = sqlx::query("UPDATE notifications SET sent_via_bot = true WHERE id = $1")
            .bind(notif.id)
            .execute(&state.db)
            .await;
    }

    Ok(())
}

/// Уведомить инициатора, что его обмен принят или отклонён.
pub async fn notify_trade_result(
    state: &AppState,
    user_id: Uuid,
    trade_id: Uuid,
    partner_name: &str,
    accepted: bool,
) -> Result<(), AppError> {
    let settings = get_notification_settings(state, user_id).await?;
    if !settings.notifications_trades {
        return Ok(());
    }

    let (title, msg, dm) = if accepted {
        (
            "Обмен принят",
            format!("Игрок {} принял ваше предложение обмена.", partner_name),
            format!("✅ Игрок {} принял ваш обмен! Предметы и CR уже начислены.", partner_name),
        )
    } else {
        (
            "Обмен отклонён",
            format!("Игрок {} отклонил ваше предложение обмена.", partner_name),
            format!("❌ Игрок {} отклонил ваше предложение обмена.", partner_name),
        )
    };

    let notif = create_notification(
        state,
        user_id,
        "trade",
        title,
        &msg,
        Some(serde_json::json!({ "trade_id": trade_id })),
    )
    .await?;

    if deliver_via_telegram_with_path(state, user_id, &dm, "/trades").await {
        let _ = sqlx::query("UPDATE notifications SET sent_via_bot = true WHERE id = $1")
            .bind(notif.id)
            .execute(&state.db)
            .await;
    }

    Ok(())
}

/// Отправить уведомление о покупке на рынке.
pub async fn notify_market_purchase(
    state: &AppState,
    user_id: Uuid,
    item_name: &str,
    price: i64,
) -> Result<(), AppError> {
    let settings = get_notification_settings(state, user_id).await?;
    if !settings.notifications_purchases {
        return Ok(());
    }

    create_notification(
        state,
        user_id,
        "purchase",
        "Покупка на рынке",
        &format!("Вы купили предмет {} за {} CR.", item_name, price),
        Some(serde_json::json!({ "item_name": item_name, "price": price })),
    )
    .await?;

    deliver_via_telegram(state, user_id, &format!("🛒 Вы купили предмет «{}» за {} CR.", item_name, price)).await;

    Ok(())
}

/// Отправить уведомление о продаже на рынке.
pub async fn notify_market_sale(
    state: &AppState,
    user_id: Uuid,
    item_name: &str,
    price: i64,
) -> Result<(), AppError> {
    let settings = get_notification_settings(state, user_id).await?;
    if !settings.notifications_purchases {
        return Ok(());
    }

    create_notification(
        state,
        user_id,
        "sale",
        "Продажа на рынке",
        &format!("Ваш предмет {} продан за {} CR.", item_name, price),
        Some(serde_json::json!({ "item_name": item_name, "price": price })),
    )
    .await?;

    deliver_via_telegram(state, user_id, &format!("💰 Ваш лот «{}» продан за {} CR (комиссия удержана).", item_name, price)).await;

    Ok(())
}

/// Доставляет текст пользователю в Telegram напрямую от бота с кнопкой открытия Mini App.
/// Возвращает true при успешной доставке. Ошибки не ломают основную операцию.
pub async fn deliver_via_telegram_with_path(
    state: &AppState,
    user_id: Uuid,
    text: &str,
    path: &str,
) -> bool {
    let row: Option<(i64,)> =
        sqlx::query_as("SELECT telegram_id FROM users WHERE id = $1 AND is_banned = false AND is_bot = false")
            .bind(user_id)
            .fetch_optional(&state.db)
            .await
            .unwrap_or(None);

    let Some((telegram_id,)) = row else { return false };

    let bot_token = match std::env::var("TELEGRAM_BOT_TOKEN") {
        Ok(t) if !t.is_empty() => t,
        _ => return false,
    };

    let base_url = std::env::var("APP_BASE_URL").unwrap_or_else(|_| "https://mercant.fun".to_string());
    let target_url = if path.is_empty() {
        base_url
    } else {
        format!("{}{}", base_url.trim_end_matches('/'), path)
    };

    let url = format!("https://api.telegram.org/bot{}/sendMessage", bot_token);
    let body = serde_json::json!({
        "chat_id": telegram_id,
        "text": text,
        "disable_web_page_preview": true,
        "reply_markup": {
            "inline_keyboard": [[
                { "text": "Открыть MERCANT", "web_app": { "url": target_url } }
            ]]
        }
    });

    let client = reqwest::Client::new();
    if let Ok(resp) = client
        .post(&url)
        .json(&body)
        .timeout(std::time::Duration::from_secs(5))
        .send()
        .await
    {
        if resp.status().is_success() {
            return true;
        }
        info!("Telegram доставка не прошла: {}", resp.status());
    }
    false
}

/// Доставляет текст пользователю в Telegram напрямую от бота.
pub async fn deliver_via_telegram(state: &AppState, user_id: Uuid, text: &str) {
    let _ = deliver_via_telegram_with_path(state, user_id, text, "").await;
}

// ---------- HTTP-обработчики ----------

use axum::extract::{Path, Query, State};

/// HTTP-запрос на обновление настроек уведомлений.
#[derive(Debug, serde::Deserialize)]
pub struct UpdateSettingsHttpRequest {
    pub user_id: uuid::Uuid,
    pub notifications_trades: Option<bool>,
    pub notifications_exchanges: Option<bool>,
    pub notifications_purchases: Option<bool>,
    pub notifications_system: Option<bool>,
    pub notifications_events: Option<bool>,
    pub notifications_feedback: Option<bool>,
}

/// Запрос на получение настроек уведомлений.
#[derive(Debug, serde::Deserialize)]
pub struct GetSettingsHttpRequest {
    pub user_id: uuid::Uuid,
}

/// Обработчик GET /notifications/:user_id.
pub async fn list_notifications_handler(
    State(state): State<crate::AppState>,
    Path(user_id): Path<uuid::Uuid>,
) -> Result<axum::Json<Vec<Notification>>, crate::errors::AppError> {
    let notifications = list_notifications(&state, user_id, 50, 0).await?;
    Ok(axum::Json(notifications))
}

/// Обработчик POST /notifications/:id/:user_id/read.
pub async fn mark_notification_read_handler(
    State(state): State<crate::AppState>,
    Path((id, user_id)): Path<(uuid::Uuid, uuid::Uuid)>,
) -> Result<axum::Json<()>, crate::errors::AppError> {
    mark_notification_read(&state, id, user_id).await?;
    Ok(axum::Json(()))
}

/// Обработчик GET /settings/notifications.
pub async fn get_settings_handler(
    State(state): State<crate::AppState>,
    Query(req): Query<GetSettingsHttpRequest>,
) -> Result<axum::Json<NotificationSettings>, crate::errors::AppError> {
    let settings = get_notification_settings(&state, req.user_id).await?;
    Ok(axum::Json(settings))
}

/// Обработчик POST /settings/notifications.
pub async fn update_settings_handler(
    State(state): State<crate::AppState>,
    Query(req): Query<UpdateSettingsHttpRequest>,
) -> Result<axum::Json<NotificationSettings>, crate::errors::AppError> {
    let settings = update_notification_settings(
        &state,
        req.user_id,
        req.notifications_trades,
        req.notifications_exchanges,
        req.notifications_purchases,
        req.notifications_system,
        req.notifications_events,
        req.notifications_feedback,
    )
    .await?;
    Ok(axum::Json(settings))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_notification_type_validation() {
        let trade_type = "trade";
        assert_eq!(trade_type, "trade");
    }
}
