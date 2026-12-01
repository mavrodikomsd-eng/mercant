use crate::auth;
use crate::services::balances;
use crate::services::businesses;
use crate::services::collections;
use crate::services::items;
use crate::services::marketplace;
use crate::AppState;
use axum::{
    http::Method,
    routing::{get, post},
    Router,
};

use crate::services::achievements;
use crate::services::auctions;
use crate::services::features;
use crate::services::notifications;
use crate::services::npcs;
use crate::services::referrals;
use crate::services::rewards;
use crate::services::quests;
use crate::services::bugreports;
use crate::services::casino;
use crate::services::chat_games;
use crate::services::games;
use crate::services::trades;
use crate::services::profile;
use crate::services::premium;
use crate::services::promos;
use crate::services::giveaways;
use crate::services::admin;

/// Определяет все HTTP-маршруты бэкенда.
/// Этапы: Фаза 2 (авторизация, балансы, предметы, инвентарь),
/// Фаза 3 (коллекции, задания, достижения, NPC-магазин/скупщик).
pub fn routes() -> Router<AppState> {
    Router::new()
        // Проверка работоспособности
        .route("/health", get(health))
        // Авторизация Telegram Mini App
        .route("/auth/initdata", post(auth::initdata_handler))
        .route("/presence", post(auth::presence_handler))
        .route(
            "/auth/balance-by-telegram",
            get(auth::balance_by_telegram_handler),
        )
        .route(
            "/auth/inventory-by-telegram",
            get(auth::inventory_by_telegram_handler),
        )
        .route(
            "/auth/profile-by-telegram",
            get(auth::profile_by_telegram_handler),
        )
        .route(
            "/auth/streak-by-telegram",
            post(auth::streak_by_telegram_handler),
        )
        .route(
            "/auth/collections-by-telegram",
            get(auth::collections_by_telegram_handler),
        )
        .route("/auth/leaderboard", get(auth::leaderboard_handler))
        // Балансы и выписка
        .route("/balances/transactions", get(balances::transactions_handler))
        .route("/balances/:user_id", get(balances::get_balance_handler))
        .route("/balances/credit", post(balances::credit_handler))
        .route("/balances/credit-by-telegram", post(balances::credit_by_telegram_handler))
        .route("/balances/debit", post(balances::debit_handler))
        .route("/balances/transfer", post(balances::transfer_handler))
        // Предметы (каталог)
        .route("/items", get(items::list_items_handler))
        .route("/items/:id", get(items::get_item_handler))
        // Инвентарь пользователя
        .route("/inventory/:user_id", get(items::get_inventory_handler))
        .route("/inventory/:instance_id/lock", post(items::toggle_lock_handler))
        // Создание экземпляра предмета (для системы/наград)
        .route(
            "/items/instances",
            post(items::create_item_instance_handler),
        )
        // Коллекции
        .route(
            "/collections",
            get(collections::list_collections_with_progress_handler)
                .post(collections::list_collections_with_progress_handler),
        )
        .route(
            "/collections/:id/items",
            get(collections::get_collection_items_handler)
                .post(collections::get_collection_items_handler),
        )
        .route(
            "/collections/:id/claim",
            post(collections::claim_collection_reward_handler),
        )
        // Задания
        .route("/quests", get(quests::list_active_quests_handler))
        .route("/quests/:id", get(quests::get_quest_handler))
        .route(
            "/quests/:id/claim",
            post(quests::claim_quest_reward_handler),
        )
        // Баг-баунти
        .route("/feedback/bug", post(bugreports::create_bug_report_handler))
        .route("/admin/bug-reports", get(bugreports::list_bug_reports_handler))
        .route("/admin/feedback/reward", post(bugreports::reward_feedback_handler))
        .route("/admin/feedback/reject", post(bugreports::reject_feedback_handler))
        // Промокоды и канал
        .route("/channel", get(admin::public_channel_handler))
        .route("/promos/redeem", post(promos::redeem_handler))
        .route("/promos/redeem-by-telegram", post(promos::redeem_by_telegram_handler))
        .route("/promos/my-discount", get(promos::my_discount_handler))
        .route("/promos/active-discount-by-telegram", get(promos::active_discount_by_telegram_handler))
        .route("/promos/consume-discount", post(promos::consume_discount_handler))
        // Розыгрыши
        .route("/giveaways", get(giveaways::list_giveaways_handler))
        .route("/giveaways/:id/join", post(giveaways::join_giveaway_handler))
        .route("/giveaways/join-by-telegram", post(giveaways::join_by_telegram_handler))
        // Админ-панель (строго по telegram_id в X-Init-Data)
        .route("/errors/client", post(admin::client_error_handler))
        .route("/admin/stats", get(admin::stats_handler))
        .route("/admin/settings/channel", post(admin::update_channel_handler))
        .route("/admin/broadcast", post(admin::broadcast_handler))
        .route("/admin/logs", get(admin::list_logs_handler))
        .route("/admin/logs/clear", post(admin::clear_logs_handler))
        .route("/admin/users", get(admin::list_users_handler))
        .route("/admin/users/:id/balance", post(admin::adjust_balance_handler))
        .route("/admin/users/:id/give-item", post(admin::give_item_handler))
        .route("/admin/users/:id/ban", post(admin::ban_user_handler))
        .route("/admin/promos", get(promos::admin_list_promos_handler).post(promos::admin_create_promo_handler))
        .route("/admin/promos/:id/toggle", post(promos::admin_toggle_promo_handler))
        .route("/admin/promos/:id/publish", post(promos::admin_publish_promo_handler))
        .route("/admin/giveaways", get(giveaways::admin_list_giveaways_handler).post(giveaways::admin_create_giveaway_handler))
        .route("/admin/giveaways/:id/finish", post(giveaways::admin_finish_giveaway_handler))
        .route("/admin/giveaways/:id/cancel", post(giveaways::admin_cancel_giveaway_handler))
        .route("/admin/giveaways/:id/publish", post(giveaways::admin_publish_giveaway_handler))
        // Достижения
        .route(
            "/achievements",
            get(achievements::list_achievements_with_progress_handler)
                .post(achievements::list_achievements_with_progress_handler),
        )
        .route(
            "/achievements/:id",
            get(achievements::get_achievement_handler),
        )
        .route(
            "/achievements/:id/claim",
            post(achievements::claim_achievement_reward_handler),
        )
        // NPC-магазин и скупщик
        .route("/npc/shop", get(npcs::list_npc_shop_handler))
        .route("/npc/buy", post(npcs::buy_from_npc_handler))
        .route("/npc/sell", post(npcs::sell_to_npc_handler))
        // Рынок (пользовательские объявления)
        .route("/marketplace", get(marketplace::list_marketplace_handler))
        .route(
            "/marketplace/listings",
            post(marketplace::create_listing_handler),
        )
        .route(
            "/marketplace/listings/:id/buy",
            post(marketplace::buy_listing_handler),
        )
        .route(
            "/marketplace/listings/:id/cancel",
            post(marketplace::cancel_listing_handler),
        )
        // Обмены
        .route("/trades", get(trades::list_trades_handler))
        .route("/trades", post(trades::create_trade_handler))
        .route("/trades/:id/accept", post(trades::accept_trade_handler))
        .route("/trades/:id/reject", post(trades::reject_trade_handler))
        .route("/trades/:id/cancel", post(trades::cancel_trade_handler))
        // Казино — серверно-авторитетное: RNG и множители только на сервере, личность из X-Init-Data
        .route("/casino/crash/start", post(casino::crash_start_handler))
        .route("/casino/crash/:id/status", get(casino::crash_status_handler))
        .route("/casino/crash/:id/cashout", post(casino::crash_cashout_handler))
        .route("/casino/case/open", post(casino::case_open_handler))
        .route("/casino/wheel/spin", post(casino::wheel_spin_handler))
        // Аркадные мини-игры (награда CR за мастерство с дневным лимитом)
        .route("/games/summary", get(games::summary_handler))
        .route("/games/start", post(games::start_handler))
        .route("/games/finish", post(games::finish_handler))
        // Ежедневный дроп — идентичность из X-Init-Data
        .route("/rewards/daily", get(rewards::daily_status_handler).post(rewards::daily_claim_handler))
        .route("/rewards/streak", get(rewards::streak_status_handler).post(rewards::streak_claim_handler))
        .route("/profile/showcase", get(profile::showcase_get_handler).post(profile::showcase_set_handler))
        .route("/premium/activate-by-telegram", post(premium::activate_by_telegram_handler))
        .route("/premium/status", get(premium::status_handler))
        .route("/support/invoice", post(premium::create_support_invoice_handler))
        .route("/chat/drop", post(chat_games::chat_drop_handler))
        .route("/chat/duel", post(chat_games::chat_duel_handler))
        .route("/chat/steal", post(chat_games::chat_steal_handler))
        .route("/chat/flex", post(chat_games::chat_flex_handler))
        .route("/players", get(profile::search_players_handler))
        .route("/players/:username", get(profile::player_profile_handler))
        .route("/inventory/smelt", post(items::smelt_duplicates_handler))
        .route("/inventory/craft", post(items::craft_upgrade_handler))
        .route("/auctions", get(auctions::list_auctions_handler).post(auctions::create_auction_handler))
        .route("/auctions/:id/bid", post(auctions::place_bid_handler))
        .route("/auctions/:id/cancel", post(auctions::cancel_auction_handler))
        // Кейсы с ключами, контракты NPC и кланы
        .route("/cases", get(features::get_cases_handler))
        .route("/cases/buy-key", post(features::buy_key_handler))
        .route("/cases/:code/open", post(features::open_case_handler))
        .route("/contracts", get(features::list_contracts_handler))
        .route("/contracts/:id/fulfill", post(features::fulfill_contract_handler))
        .route("/clans", get(features::list_clans_handler).post(features::create_clan_handler))
        .route("/clans/:id/join", post(features::join_clan_handler))
        .route("/clans/leave", post(features::leave_clan_handler))
        .route("/clans/donate", post(features::donate_clan_handler))
        .route("/clans/upgrade", post(features::upgrade_clan_handler))
        .route("/tech", get(features::tech_info_handler))
        .route("/rewards/referral", post(referrals::claim_referral_handler).get(referrals::referral_stats_handler))
        // Предприятия
        .route(
            "/businesses/:user_id",
            get(businesses::list_businesses_handler),
        )
        .route(
            "/businesses/:business_id/:user_id",
            get(businesses::get_business_handler),
        )
        .route("/businesses", post(businesses::create_business_handler))
        .route(
            "/businesses/:business_id/upgrade",
            post(businesses::upgrade_business_handler),
        )
        .route(
            "/businesses/:business_id/sell",
            post(businesses::sell_business_handler),
        )
        .route(
            "/businesses/:business_id/:user_id/claim-income",
            post(businesses::claim_business_income_handler),
        )
        // Расчёт пассивного дохода (админ/серверный)
        .route(
            "/admin/businesses/calculate-income",
            post(businesses::calculate_passive_income_handler),
        )
        // Уведомления
        .route(
            "/notifications/:user_id",
            get(notifications::list_notifications_handler),
        )
        .route(
            "/notifications/:id/:user_id/read",
            post(notifications::mark_notification_read_handler),
        )
        .route(
            "/settings/notifications",
            get(notifications::get_settings_handler),
        )
        .route(
            "/settings/notifications",
            post(notifications::update_settings_handler),
        )
        // Middleware: логирование и CORS
        .layer(tower_http::trace::TraceLayer::new_for_http())
        .layer(
            tower_http::cors::CorsLayer::new()
                .allow_origin(tower_http::cors::Any)
                .allow_methods([Method::GET, Method::POST])
                .allow_headers(tower_http::cors::Any),
        )
}

/// Проверка работоспособности сервера.
async fn health() -> &'static str {
    "ok"
}

/// Middleware для записи всех HTTP-ошибок (>= 400) в таблицу error_logs для диагностики в админке.
pub async fn error_log_layer(
    axum::extract::State(state): axum::extract::State<AppState>,
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    let method = req.method().to_string();
    let path = req.uri().path().to_string();
    let query = req.uri().query().map(|q| format!("?{}", q)).unwrap_or_default();
    let endpoint = format!("{} {}{}", method, path, query);

    let res = next.run(req).await;
    let status = res.status().as_u16();

    if status >= 400 && path != "/health" && path != "/errors/client" {
        let internal_detail = res
            .extensions()
            .get::<crate::errors::InternalErrorDetail>()
            .map(|d| d.0.clone())
            .unwrap_or_default();

        let (parts, body) = res.into_parts();
        let bytes = axum::body::to_bytes(body, 8192).await.unwrap_or_default();
        let raw_text = String::from_utf8_lossy(&bytes).into_owned();
        let msg = serde_json::from_str::<serde_json::Value>(&raw_text)
            .ok()
            .and_then(|v| v.get("error").and_then(|e| e.as_str()).map(|s| s.to_string()))
            .unwrap_or_else(|| {
                if raw_text.trim().is_empty() {
                    format!("HTTP {}", status)
                } else {
                    raw_text.clone()
                }
            });
        let level = if status >= 500 { "error" } else { "warn" };

        tokio::spawn(async move {
            crate::services::admin::record_error_log(
                &state,
                "backend",
                level,
                &endpoint,
                Some(status as i32),
                &msg,
                &internal_detail,
                None,
            )
            .await;
        });

        return axum::response::Response::from_parts(parts, axum::body::Body::from(bytes));
    }

    res
}
