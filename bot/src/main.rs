use reqwest::Client;
use serde::Deserialize;
use serde_json::json;
use std::collections::HashSet;
use std::env;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

static CLAIMED_DUELS: OnceLock<Mutex<HashSet<(i64, i32, u64)>>> = OnceLock::new();
static NEXT_DUEL_SEQ: AtomicU64 = AtomicU64::new(1);

fn duel_registry() -> &'static Mutex<HashSet<(i64, i32, u64)>> {
    CLAIMED_DUELS.get_or_init(|| Mutex::new(HashSet::new()))
}
use teloxide::dispatching::UpdateHandler;
use teloxide::prelude::*;
use teloxide::types::{CallbackQuery, InlineKeyboardButton, InlineKeyboardMarkup, InlineQuery, PreCheckoutQuery, SuccessfulPayment};
use tracing::{error, info};

/// URL бэкенда API (из переменной окружения BOT_API_BASE_URL)
fn api_base_url() -> String {
    env::var("BOT_API_BASE_URL").unwrap_or_else(|_| "http://localhost:8080".to_string())
}

/// Сервисный ключ для доверенных операций (начисление CR после оплаты звёздами).
fn service_key() -> String {
    env::var("SERVICE_API_KEY").unwrap_or_default()
}

fn bot_token() -> String {
    env::var("TELOXIDE_TOKEN").unwrap_or_default()
}

/// Список команд бота с описаниями на русском языке.
const COMMANDS_DESCRIPTIONS: &str = "\
/drop — Бесплатный чат-дроп (КД 30 мин)\n\
/duel [ставка] — Дуэль на CR (ответом или в чат)\n\
/steal — Попытаться стащить CR (ответом на сообщение)\n\
/flex — Показать лучший предмет и баланс в чате\n\
/top — Таблица лидеров и рейтинги\n\
/start — Начать работу с ботом и зарегистрироваться\n\
/balance — Показать баланс CR\n\
/inventory — Показать инвентарь предметов\n\
/market — Открыть рынок\n\
/profile — Показать профиль игрока\n\
/streak — Собрать награду за стрик входов\n\
/promo — Активировать промокод\n\
/topup — Пополнить баланс звёздами\n\
/premium — Premium за звёзды: корона в топе\n\
/feedback — Отправить обратную связь\n\
/help — Помощь и список команд";

/// Пакеты пополнения: (звёзды, CR с бонусом, подпись кнопки).
const TOPUP_PACKAGES: [(i64, i64, &str); 4] = [
    (5, 50, "50 CR — 5⭐ (старт)"),
    (100, 1000, "1000 CR — 100⭐"),
    (500, 5250, "5250 CR — 500⭐ (+5%)"),
    (1000, 11000, "11000 CR — 1000⭐ (+10%)"),
];

/// Планы Premium: (код, звёзды, подпись кнопки). Активация на бэкенде POST /premium/activate-by-telegram.
const PREMIUM_PLANS: [(&str, i64, &str); 3] = [
    ("month", 250, "Premium на месяц — 250⭐"),
    ("year", 2490, "Premium на год — 2490⭐"),
    ("life", 9990, "Premium навсегда — 9990⭐"),
];

/// Человекочитаемое название плана Premium.
fn plan_human(code: &str) -> &'static str {
    match code {
        "month" => "на месяц",
        "year" => "на год",
        "life" => "навсегда",
        _ => "",
    }
}

/// Ответ баланса от бэкенда.
#[derive(Debug, Deserialize)]
struct BalanceResponse {
    cr: i64,
}

/// Ответ профиля от бэкенда.
#[derive(Debug, Deserialize)]
struct ProfileResponse {
    level: i32,
    xp: i64,
    rep: i64,
}

/// Ответ сбора стрика по telegram_id (бот).
#[derive(Debug, Deserialize)]
struct StreakByTelegramResponse {
    streak: i32,
    reward_cr: i64,
}

/// Прогресс одной коллекции для бота.
#[derive(Debug, Deserialize)]
#[allow(dead_code)]
struct CollectionProgressResponse {
    collection_id: String,
    name: String,
    items_collected: i32,
    items_total: i32,
    is_completed: bool,
    reward_claimed: bool,
    reward_cr: i64,
}

/// Ответ со списком коллекций по telegram_id (бот).
#[derive(Debug, Deserialize)]
struct CollectionsByTelegramResponse {
    collections: Vec<CollectionProgressResponse>,
}

/// Ответ инвентаря от бэкенда.
#[derive(Debug, Deserialize)]
struct InventoryResponse {
    items: Vec<InventoryItem>,
}

#[derive(Debug, Deserialize)]
#[allow(dead_code)]
struct InventoryItem {
    id: String,
    name: String,
    rarity: String,
}

/// Запись таблицы лидеров.
#[derive(Debug, Deserialize)]
struct LeaderboardEntry {
    username: Option<String>,
    cr: i64,
    level: i32,
}

/// Парсинг команды из текста сообщения. Возвращает (команда, аргументы).
fn parse_command(text: &str) -> Option<(&str, &str)> {
    let text = text.trim();
    if text.starts_with('/') {
        let rest = &text[1..];
        let mut parts = rest.splitn(2, ' ');
        let cmd_full = parts.next().unwrap_or("");
        let cmd = cmd_full.split('@').next().unwrap_or(cmd_full);
        let args = parts.next().unwrap_or("");
        Some((cmd, args))
    } else {
        None
    }
}

/// Ответ активной скидки на звёзды от бэкенда.
#[derive(Debug, Deserialize)]
struct ActiveDiscountResponse {
    redemption_id: Option<String>,
    code: Option<String>,
    discount_pct: i32,
}

async fn fetch_active_discount(client: &Client, telegram_id: i64) -> Option<(String, String, i32)> {
    let url = format!(
        "{}/promos/active-discount-by-telegram?telegram_id={}",
        api_base_url(),
        telegram_id
    );
    let resp = client
        .get(&url)
        .header("X-Service-Key", service_key())
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let data: ActiveDiscountResponse = resp.json().await.ok()?;
    match (data.redemption_id, data.code, data.discount_pct) {
        (Some(id), Some(code), pct) if pct > 0 => Some((id, code, pct)),
        _ => None,
    }
}

fn apply_star_discount(stars: i64, pct: i32) -> i64 {
    if pct > 0 && pct < 100 {
        ((stars * (100 - pct as i64) + 50) / 100).max(1)
    } else {
        stars
    }
}

/// Обработчик команды /start.
async fn cmd_start(bot: Bot, msg: Message, args: &str, client: Client) -> Result<(), teloxide::RequestError> {
    let my_tg = msg.from().map(|u| u.id.0 as i64).unwrap_or(0);
    // Deep-link из Mini App: /start topup → сразу показать пакеты пополнения
    if args.trim() == "topup" {
        return topup_menu(bot, msg.chat.id, &client, my_tg).await;
    }
    // Deep-link из Mini App: /start support_<stars> → счёт на добровольную поддержку
    if let Some(stars_str) = args.trim().strip_prefix("support_") {
        if let Ok(stars) = stars_str.parse::<i64>() {
            if (1..=10_000).contains(&stars) {
                send_invoice(
                    &bot,
                    msg.chat.id,
                    "Поддержка проекта MERCANT",
                    &format!("Добровольная поддержка развития игры и сервера ({}⭐)", stars),
                    &format!("support:{}", stars),
                    stars,
                )
                .await;
                return Ok(());
            }
        }
    }
    // Deep-link из Mini App: /start premium_month|premium_year|premium_life → сразу счёт
    for (code, stars, label) in PREMIUM_PLANS {
        if args.trim() == format!("premium_{}", code) {
            let discount = fetch_active_discount(&client, my_tg).await;
            let (final_stars, payload, desc_extra) = if let Some((rid, dcode, pct)) = discount {
                let s = apply_star_discount(stars, pct);
                (
                    s,
                    format!("premium:{}:promo:{}", code, rid),
                    format!(" (скидка {}% по коду {})", pct, dcode),
                )
            } else {
                (stars, format!("premium:{}", code), String::new())
            };
            send_invoice(
                &bot,
                msg.chat.id,
                label,
                &format!("Premium-подписка MERCANT: {}{}", plan_human(code), desc_extra),
                &payload,
                final_stars,
            )
            .await;
            return Ok(());
        }
    }
    // Deep-link из канала на розыгрыш: /start gw_<uuid>
    if let Some(gw_id) = args.trim().strip_prefix("gw_") {
        let url = format!("{}/giveaways/join-by-telegram", api_base_url());
        let resp = client
            .post(&url)
            .header("X-Service-Key", service_key())
            .json(&json!({ "telegram_id": my_tg, "giveaway_id": gw_id }))
            .send()
            .await;
        match resp {
            Ok(r) if r.status().is_success() => {
                let v: serde_json::Value = r.json().await.unwrap_or_default();
                let title = v.get("title").and_then(|x| x.as_str()).unwrap_or("Розыгрыш");
                let count = v.get("participants_count").and_then(|x| x.as_i64()).unwrap_or(1);
                let already = v.get("already").and_then(|x| x.as_bool()).unwrap_or(false);
                let text = if already {
                    format!("✅ Ты уже участвуешь в розыгрыше «{}»!\nВсего участников: {}", title, count)
                } else {
                    format!("🎉 Заявка принята! Ты участвуешь в розыгрыше «{}».\nВсего участников: {}", title, count)
                };
                bot.send_message(msg.chat.id, text).send().await?;
            }
            Ok(r) => {
                let v: serde_json::Value = r.json().await.unwrap_or_default();
                let err = v.get("error").and_then(|x| x.as_str()).unwrap_or("не удалось принять участие");
                bot.send_message(msg.chat.id, format!("⚠️ {}", err)).send().await?;
            }
            Err(_) => {
                bot.send_message(msg.chat.id, "Не удалось подключиться к серверу. Попробуй чуть позже.")
                    .send()
                    .await?;
            }
        }
        return Ok(());
    }
    // Реферальная ссылка: /start ref_<telegram_id пригласившего>
    if let Some(inv) = args.trim().strip_prefix("ref_") {
        if let Ok(inviter_tg) = inv.parse::<i64>() {
            let my_tg = msg.from().map(|u| u.id.0 as i64).unwrap_or(0);
            if inviter_tg > 0 && inviter_tg != my_tg {
                match process_referral(&client, my_tg, inviter_tg, msg.from()).await {
                    Ok((inv_reward, op_reward)) => {
                        bot.send_message(
                            msg.chat.id,
                            format!(
                                "🎁 Ты пришёл по ссылке от друга!\n\
                                 • Тебе: {} CR\n\
                                 • Ему: {} CR\n\n\
                                 Открывай Mini App и погнали собирать коллекции.",
                                op_reward, inv_reward
                            ),
                        )
                        .send()
                        .await?;
                        return Ok(());
                    }
                    Err(e) => {
                        error!("рефералка не применилась: {e}");
                    }
                }
            }
        }
    }
    bot.send_message(
        msg.chat.id,
        "Добро пожаловать в MERCANT!\n\n\
         Социальная коллекционная экономическая игра.\n\
         Используйте Mini App для полноценной игры или команды бота для быстрых действий.\n\n\
         Доступные команды:\n\
         /balance — баланс CR\n\
         /inventory — инвентарь\n\
         /market — рынок\n\
         /profile — профиль\n\
         /streak — награда за стрик входов\n\
         /promo КОД — активировать промокод\n\
         /top — таблица лидеров\n\
         /topup — пополнить звёздами\n\
/premium — Premium за звёзды\n\
         /feedback — обратная связь\n\
         /help — помощь",
    )
    .send()
    .await?;
    Ok(())
}

/// Меню пополнения звёздами: инлайн-кнопки с пакетами (учитывает активную скидку по промокоду).
async fn topup_menu(bot: Bot, chat_id: ChatId, client: &Client, telegram_id: i64) -> Result<(), teloxide::RequestError> {
    let discount = fetch_active_discount(client, telegram_id).await;
    let buttons: Vec<Vec<InlineKeyboardButton>> = TOPUP_PACKAGES
        .iter()
        .map(|(stars, cr, label)| {
            if let Some((ref rid, _, pct)) = discount {
                let d_stars = apply_star_discount(*stars, pct);
                vec![InlineKeyboardButton::callback(
                    format!("{} CR — {}⭐ (вместо {}⭐, -{}%)", cr, d_stars, stars, pct),
                    format!("topup:{}:{}:{}", d_stars, cr, rid),
                )]
            } else {
                vec![InlineKeyboardButton::callback(
                    *label,
                    format!("topup:{}:{}", stars, cr),
                )]
            }
        })
        .collect();
    let markup = InlineKeyboardMarkup::new(buttons);
    let extra = if let Some((_, ref code, pct)) = discount {
        format!("\n\n🎟️ Активна скидка -{}% по промокоду {} (действует на 1 покупку)!", pct, code)
    } else {
        String::new()
    };
    bot.send_message(
        chat_id,
        format!(
            "Пополнение баланса звёздами Telegram:\n\n\
             Выбери пакет — пришлю счёт. 1⭐ = 10 CR и больше в больших пакетах.{}",
            extra
        ),
    )
    .reply_markup(markup)
    .send()
    .await?;
    Ok(())
}

/// Отправка счёта на оплату звёздами (raw Bot API: currency XTR).
async fn send_invoice(bot: &Bot, chat_id: ChatId, title: &str, description: &str, payload: &str, stars: i64) {
    let url = format!("https://api.telegram.org/bot{}/sendInvoice", bot_token());
    let body = json!({
        "chat_id": chat_id.0,
        "title": title,
        "description": description,
        "payload": payload,
        "currency": "XTR",
        "prices": [{ "label": title, "amount": stars }]
    });
    let client = Client::new();
    match client.post(&url).json(&body).send().await {
        Ok(resp) => {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            if !status.is_success() {
                error!("sendInvoice {}: {}", status, text);
            }
        }
        Err(e) => error!("sendInvoice ошибка: {e}"),
    }
}

fn display_tg_user(u: &teloxide::types::User) -> String {
    u.username
        .as_deref()
        .map(|un| format!("@{un}"))
        .unwrap_or_else(|| u.first_name.clone())
}

fn tg_actor_json(u: &teloxide::types::User) -> serde_json::Value {
    json!({
        "telegram_id": u.id.0 as i64,
        "username": u.username,
        "first_name": u.first_name,
    })
}

fn rarity_badge(r: &str) -> &'static str {
    match r {
        "mythic" => "🔴 Мифик",
        "legendary" => "🟠 Легендарный",
        "epic" => "🟣 Эпический",
        "rare" => "🔵 Редкий",
        "uncommon" => "🟢 Необычный",
        _ => "⚪ Обычный",
    }
}

async fn answer_cb_alert(client: &Client, callback_id: &str, text: Option<&str>) {
    let url = format!("https://api.telegram.org/bot{}/answerCallbackQuery", bot_token());
    let body = match text {
        Some(t) => json!({ "callback_query_id": callback_id, "text": t, "show_alert": true }),
        None => json!({ "callback_query_id": callback_id }),
    };
    let _ = client.post(&url).json(&body).send().await;
}

/// Обработчик чат-дропа (/drop или кнопка "Крутануть тоже"). Возвращает None при успехе, Some(alert) при КД.
async fn run_chat_drop(
    bot: &Bot,
    chat_id: ChatId,
    user: &teloxide::types::User,
    client: &Client,
    from_callback: bool,
) -> Option<String> {
    let url = format!("{}/chat/drop", api_base_url());
    let resp = client
        .post(&url)
        .header("X-Service-Key", service_key())
        .json(&tg_actor_json(user))
        .send()
        .await;

    let v: serde_json::Value = match resp {
        Ok(r) if r.status().is_success() => r.json().await.unwrap_or_default(),
        Ok(r) => {
            let msg = format!("Ошибка дропа ({})", r.status());
            if from_callback {
                return Some(msg);
            }
            let _ = bot.send_message(chat_id, msg).send().await;
            return None;
        }
        Err(_) => return Some("Сервер временно недоступен.".to_string()),
    };

    let ok = v.get("ok").and_then(|x| x.as_bool()).unwrap_or(false);
    let who = display_tg_user(user);
    if !ok {
        let sec = v.get("cooldown_sec").and_then(|x| x.as_i64()).unwrap_or(60);
        let mins = (sec + 59) / 60;
        let msg = format!("⏳ {}, следующий чат-дроп будет доступен через {} мин.", who, mins);
        if from_callback {
            return Some(msg);
        }
        let _ = bot.send_message(chat_id, msg).send().await;
        return None;
    }

    let kind = v.get("kind").and_then(|x| x.as_str()).unwrap_or("cr");
    let bal = v.get("balance").and_then(|x| x.as_i64()).unwrap_or(0);
    let is_new = v.get("is_new").and_then(|x| x.as_bool()).unwrap_or(false);
    let welcome = if is_new {
        "\n🎉 Добро пожаловать в MERCANT! Стартовый бонус +1500 CR уже на счету."
    } else {
        ""
    };

    let text = if kind == "item" {
        let name = v.get("item_name").and_then(|x| x.as_str()).unwrap_or("Предмет");
        let rar = v.get("item_rarity").and_then(|x| x.as_str()).unwrap_or("common");
        let price = v.get("item_price").and_then(|x| x.as_i64()).unwrap_or(0);
        format!(
            "🎁 {} открыл чат-дроп и выбил предмет!\n\n📦 {} ({})\n💵 Оценка: ~{} CR\n💰 Баланс: {} CR{}",
            who, name, rarity_badge(rar), price, bal, welcome
        )
    } else if kind == "junk" {
        let cr = v.get("cr_gained").and_then(|x| x.as_i64()).unwrap_or(25);
        format!(
            "🥫 {} порылся в ящике и нашёл только ржавую гайку + {} CR.\n💰 Баланс: {} CR{}",
            who, cr, bal, welcome
        )
    } else {
        let cr = v.get("cr_gained").and_then(|x| x.as_i64()).unwrap_or(100);
        format!(
            "💰 {} открыл чат-дроп и забрал +{} CR!\n🏦 Баланс: {} CR{}",
            who, cr, bal, welcome
        )
    };

    let kb = InlineKeyboardMarkup::new(vec![vec![
        InlineKeyboardButton::callback("🎁 Крутануть тоже", "chat:drop"),
        InlineKeyboardButton::url("🎮 Инвентарь", "https://t.me/mercanteebot".parse().unwrap()),
    ]]);

    let _ = bot.send_message(chat_id, text).reply_markup(kb).send().await;
    None
}

async fn cmd_duel(bot: Bot, msg: Message, args: &str, _client: Client) -> Result<(), teloxide::RequestError> {
    let Some(challenger) = msg.from() else {
        return Ok(());
    };
    let stake: i64 = args.trim().split_whitespace().next().and_then(|s| s.parse().ok()).unwrap_or(100);
    if !(10..=100_000).contains(&stake) {
        bot.send_message(msg.chat.id, "Ставка для дуэли должна быть от 10 до 100 000 CR.\nПример: `/duel 250`")
            .send()
            .await?;
        return Ok(());
    }

    let c_tg = challenger.id.0 as i64;
    let c_name = display_tg_user(challenger);

    let (target_tg, text) = if let Some(reply) = msg.reply_to_message() {
        if let Some(target) = reply.from() {
            if target.is_bot {
                bot.send_message(msg.chat.id, "Боты не ходят на дуэли — вызови живого игрока!").send().await?;
                return Ok(());
            }
            if target.id == challenger.id {
                bot.send_message(msg.chat.id, "Нельзя вызвать самого себя!").send().await?;
                return Ok(());
            }
            let t_name = display_tg_user(target);
            (
                target.id.0 as i64,
                format!("⚔️ {} вызывает {} на дуэль!\n💰 Ставка: {} CR\n\nНажми кнопку ниже, чтобы принять бой:", c_name, t_name, stake),
            )
        } else {
            (0, format!("⚔️ {} бросает открытый вызов на дуэль!\n💰 Ставка: {} CR\n\nКто первый примет?", c_name, stake))
        }
    } else {
        (0, format!("⚔️ {} бросает открытый вызов на дуэль!\n💰 Ставка: {} CR\n\nКто первый примет?", c_name, stake))
    };

    let kb = InlineKeyboardMarkup::new(vec![vec![
        InlineKeyboardButton::callback(format!("⚔️ Принять ({} CR)", stake), format!("duel:{}:{}:{}", c_tg, target_tg, stake)),
        InlineKeyboardButton::callback("❌ Отменить", format!("duel_cancel:{}", c_tg)),
    ]]);
    bot.send_message(msg.chat.id, text).reply_markup(kb).send().await?;
    Ok(())
}

async fn cmd_steal(bot: Bot, msg: Message, client: Client) -> Result<(), teloxide::RequestError> {
    let Some(thief) = msg.from() else {
        return Ok(());
    };
    let Some(victim) = msg.reply_to_message().and_then(|r| r.from()) else {
        bot.send_message(msg.chat.id, "🕵️ Ответь на сообщение игрока в чате командой `/steal`, чтобы попытаться стащить CR!")
            .send()
            .await?;
        return Ok(());
    };
    if victim.is_bot {
        bot.send_message(msg.chat.id, "У ботов нет карманов! Ответь на сообщение игрока.").send().await?;
        return Ok(());
    }
    if victim.id == thief.id {
        bot.send_message(msg.chat.id, "Переложить деньги из левого кармана в правый — так себе план.").send().await?;
        return Ok(());
    }

    let url = format!("{}/chat/steal", api_base_url());
    let resp = client
        .post(&url)
        .header("X-Service-Key", service_key())
        .json(&json!({
            "thief": tg_actor_json(thief),
            "victim": tg_actor_json(victim),
        }))
        .send()
        .await;

    match resp {
        Ok(r) if r.status().is_success() => {
            let v: serde_json::Value = r.json().await.unwrap_or_default();
            let thief_name = display_tg_user(thief);
            let victim_name = display_tg_user(victim);
            if !v.get("ok").and_then(|x| x.as_bool()).unwrap_or(false) {
                let sec = v.get("cooldown_sec").and_then(|x| x.as_i64()).unwrap_or(60);
                let mins = (sec + 59) / 60;
                bot.send_message(msg.chat.id, format!("⏳ {}, за тобой ещё приглядывают! Следующая попытка через {} мин.", thief_name, mins))
                    .send()
                    .await?;
                return Ok(());
            }
            let success = v.get("success").and_then(|x| x.as_bool()).unwrap_or(false);
            let amount = v.get("amount").and_then(|x| x.as_i64()).unwrap_or(0);
            let thief_bal = v.get("thief_balance").and_then(|x| x.as_i64()).unwrap_or(0);
            let text = if success {
                format!("🥷 {} незаметно вытащил {} CR у {}!\n💰 Баланс воришки: {} CR", thief_name, amount, victim_name, thief_bal)
            } else {
                format!("🚨 {} спалился при попытке обчистить {} и заплатил штраф {} CR!\n💰 Баланс: {} CR", thief_name, victim_name, amount, thief_bal)
            };
            bot.send_message(msg.chat.id, text).send().await?;
        }
        Ok(r) => {
            let err_json: serde_json::Value = r.json().await.unwrap_or_default();
            let msg_err = err_json.get("error").and_then(|x| x.as_str()).unwrap_or("не удалось провернуть кражу");
            bot.send_message(msg.chat.id, format!("❌ {}", msg_err)).send().await?;
        }
        Err(_) => {
            bot.send_message(msg.chat.id, "Сервер временно недоступен.").send().await?;
        }
    }
    Ok(())
}

async fn cmd_flex(bot: Bot, msg: Message, client: Client) -> Result<(), teloxide::RequestError> {
    let Some(user) = msg.from() else {
        return Ok(());
    };
    let url = format!("{}/chat/flex", api_base_url());
    let resp = client
        .post(&url)
        .header("X-Service-Key", service_key())
        .json(&tg_actor_json(user))
        .send()
        .await;

    if let Ok(r) = resp {
        if r.status().is_success() {
            let v: serde_json::Value = r.json().await.unwrap_or_default();
            let who = display_tg_user(user);
            let prem = if v.get("is_premium").and_then(|x| x.as_bool()).unwrap_or(false) { " 👑" } else { "" };
            let bal = v.get("balance").and_then(|x| x.as_i64()).unwrap_or(0);
            let lvl = v.get("level").and_then(|x| x.as_i64()).unwrap_or(1);
            let rep = v.get("rep").and_then(|x| x.as_i64()).unwrap_or(0);
            let count = v.get("items_count").and_then(|x| x.as_i64()).unwrap_or(0);
            let item_line = match (
                v.get("top_item_name").and_then(|x| x.as_str()),
                v.get("top_item_rarity").and_then(|x| x.as_str()),
            ) {
                (Some(n), Some(rar)) => {
                    let price = v.get("top_item_price").and_then(|x| x.as_i64()).unwrap_or(0);
                    format!("\n💎 Лучший предмет: {} ({}, ~{} CR)", n, rarity_badge(rar), price)
                }
                _ => "\n📦 Предметов пока нет — нажми /drop!".to_string(),
            };
            let text = format!(
                "😎 Флекс игрока {}{}\n\n💰 Баланс: {} CR\n⭐ Уровень: {} · 🤝 Реп: {}\n🎒 Предметов в сумке: {}{}",
                who, prem, bal, lvl, rep, count, item_line
            );
            let kb = InlineKeyboardMarkup::new(vec![vec![
                InlineKeyboardButton::callback("🎁 Чат-дроп", "chat:drop"),
                InlineKeyboardButton::url("🎮 Открыть MERCANT", "https://t.me/mercanteebot".parse().unwrap()),
            ]]);
            bot.send_message(msg.chat.id, text).reply_markup(kb).send().await?;
            return Ok(());
        }
    }
    bot.send_message(msg.chat.id, "Не удалось загрузить карточку игрока.").send().await?;
    Ok(())
}

/// Обработчик инлайн-кнопки пакета: отправляем счёт и игровые кнопки в чатах.
async fn handle_topup_callback(
    bot: Bot,
    q: CallbackQuery,
    client: Client,
) -> Result<(), teloxide::RequestError> {
    if let Some(data) = &q.data {
        let parts: Vec<&str> = data.split(':').collect();
        if data == "chat:drop" {
            if let Some(m) = &q.message {
                let alert = run_chat_drop(&bot, m.chat.id, &q.from, &client, true).await;
                answer_cb_alert(&client, &q.id, alert.as_deref()).await;
                return Ok(());
            }
        }
        if parts.len() == 2 && parts[0] == "duel_cancel" {
            let c_tg: i64 = parts[1].parse().unwrap_or(0);
            if q.from.id.0 as i64 != c_tg {
                answer_cb_alert(&client, &q.id, Some("Отменить вызов может только создатель дуэли.")).await;
                return Ok(());
            }
            if let Some(m) = &q.message {
                if let Ok(mut set) = duel_registry().lock() {
                    set.insert((m.chat.id.0, m.id, 0));
                }
                let _ = bot.edit_message_text(m.chat.id, m.id, "❌ Дуэль отменена.").send().await;
            }
            answer_cb_alert(&client, &q.id, None).await;
            return Ok(());
        }
        if (parts.len() == 4 || parts.len() == 5) && parts[0] == "duel" {
            let c_tg: i64 = parts[1].parse().unwrap_or(0);
            let t_tg: i64 = parts[2].parse().unwrap_or(0);
            let stake: i64 = parts[3].parse().unwrap_or(0);
            let seq: u64 = parts.get(4).and_then(|s| s.parse().ok()).unwrap_or(0);
            let clicker_tg = q.from.id.0 as i64;
            if clicker_tg == c_tg {
                answer_cb_alert(&client, &q.id, Some("Нельзя принять собственный вызов!")).await;
                return Ok(());
            }
            if t_tg != 0 && clicker_tg != t_tg {
                answer_cb_alert(&client, &q.id, Some("Этот вызов адресован другому игроку.")).await;
                return Ok(());
            }
            let claim_key = q.message.as_ref().map(|m| (m.chat.id.0, m.id, seq));
            if let Some(k) = claim_key {
                let inserted = duel_registry().lock().map(|mut s| s.insert(k)).unwrap_or(true);
                if !inserted {
                    answer_cb_alert(&client, &q.id, Some("Эта дуэль уже принята или завершена!")).await;
                    return Ok(());
                }
            }
            let url = format!("{}/chat/duel", api_base_url());
            let resp = client
                .post(&url)
                .header("X-Service-Key", service_key())
                .json(&json!({
                    "challenger": { "telegram_id": c_tg, "username": null, "first_name": null },
                    "opponent": tg_actor_json(&q.from),
                    "stake": stake,
                }))
                .send()
                .await;

            match resp {
                Ok(r) if r.status().is_success() => {
                    let v: serde_json::Value = r.json().await.unwrap_or_default();
                    let w_tg = v.get("winner_tg").and_then(|x| x.as_i64()).unwrap_or(0);
                    let w_bal = v.get("winner_balance").and_then(|x| x.as_i64()).unwrap_or(0);
                    let o_name = display_tg_user(&q.from);
                    let winner_label = if w_tg == clicker_tg {
                        format!("{} (принял вызов)", o_name)
                    } else {
                        "Вызывающий игрок".to_string()
                    };
                    if let Some(m) = &q.message {
                        let next_seq = NEXT_DUEL_SEQ.fetch_add(1, Ordering::Relaxed);
                        let res_text = format!(
                            "💥 Дуэль на {} CR завершена!\n\n🏆 Победитель: {} (+{} CR)\n💰 Баланс победителя: {} CR",
                            stake, winner_label, stake, w_bal
                        );
                        let kb = InlineKeyboardMarkup::new(vec![vec![
                            InlineKeyboardButton::callback(format!("⚔️ Реванш ({} CR)", stake), format!("duel:{}:{}:{}:{}", clicker_tg, c_tg, stake, next_seq)),
                            InlineKeyboardButton::callback("🎁 Чат-дроп", "chat:drop"),
                        ]]);
                        let _ = bot.edit_message_text(m.chat.id, m.id, res_text).reply_markup(kb).send().await;
                    }
                    answer_cb_alert(&client, &q.id, None).await;
                    return Ok(());
                }
                Ok(r) => {
                    if let Some(k) = claim_key {
                        if let Ok(mut s) = duel_registry().lock() {
                            s.remove(&k);
                        }
                    }
                    let err_json: serde_json::Value = r.json().await.unwrap_or_default();
                    let msg_err = err_json.get("error").and_then(|x| x.as_str()).unwrap_or("не удалось провести дуэль");
                    answer_cb_alert(&client, &q.id, Some(msg_err)).await;
                    return Ok(());
                }
                Err(_) => {
                    if let Some(k) = claim_key {
                        if let Ok(mut s) = duel_registry().lock() {
                            s.remove(&k);
                        }
                    }
                    answer_cb_alert(&client, &q.id, Some("Сервер временно недоступен.")).await;
                    return Ok(());
                }
            }
        }
        if (parts.len() == 3 || parts.len() == 4) && parts[0] == "topup" {
            let stars: i64 = parts[1].parse().unwrap_or(0);
            let cr: i64 = parts[2].parse().unwrap_or(0);
            let payload = if parts.len() == 4 {
                format!("cr:{}:promo:{}", cr, parts[3])
            } else {
                format!("cr:{}", cr)
            };
            if stars > 0 && cr > 0 {
                let title = format!("{} CR", cr);
                send_invoice(
                    &bot,
                    ChatId(q.from.id.0 as i64),
                    &title,
                    &format!("Пополнение баланса MERCANT: {} CR за {}⭐", cr, stars),
                    &payload,
                    stars,
                )
                .await;
            }
        }
        if (parts.len() == 2 || parts.len() == 4) && parts[0] == "premium" {
            if let Some((code, base_stars, label)) = PREMIUM_PLANS.iter().find(|(c, _, _)| *c == parts[1]) {
                let (stars, payload) = if parts.len() == 4 {
                    let s = parts[2].parse::<i64>().unwrap_or(*base_stars);
                    (s, format!("premium:{}:promo:{}", code, parts[3]))
                } else {
                    (*base_stars, format!("premium:{}", code))
                };
                send_invoice(
                    &bot,
                    ChatId(q.from.id.0 as i64),
                    label,
                    &format!("Premium-подписка MERCANT: {}", plan_human(code)),
                    &payload,
                    stars,
                )
                .await;
            }
        }
    }
    // Закрываем спиннер на кнопке (raw Bot API)
    let url = format!("https://api.telegram.org/bot{}/answerCallbackQuery", bot_token());
    let body = json!({ "callback_query_id": q.id });
    let _ = Client::new().post(&url).json(&body).send().await;
    Ok(())
}

async fn consume_promo_discount(client: &Client, redemption_id: &str) {
    let url = format!("{}/promos/consume-discount", api_base_url());
    let _ = client
        .post(&url)
        .header("X-Service-Key", service_key())
        .json(&json!({ "redemption_id": redemption_id }))
        .send()
        .await;
}

/// Обработка успешного платежа: начисление CR через бэкенд (idempotently по charge_id в описании).
async fn handle_successful_payment(
    bot: Bot,
    msg: Message,
    client: Client,
    payment: SuccessfulPayment,
) -> Result<(), teloxide::RequestError> {
    let stars = payment.total_amount as i64;
    let charge_id = payment.telegram_payment_charge_id.clone();
    let telegram_id = msg.from().map(|u| u.id.0).unwrap_or(0);

    let (base_payload, promo_redemption_id) = match payment.invoice_payload.split_once(":promo:") {
        Some((b, r)) => (b, Some(r.to_string())),
        None => (payment.invoice_payload.as_str(), None),
    };

    // Добровольная поддержка проекта: payload support:...
    if base_payload.starts_with("support:") {
        info!("получена поддержка проекта: {}⭐ от {} (charge {})", stars, telegram_id, charge_id);
        bot.send_message(
            msg.chat.id,
            format!("💖 Спасибо за поддержку MERCANT ({}⭐)! Твой вклад помогает развивать игру и сервер.", stars),
        )
        .send()
        .await?;
        return Ok(());
    }

    // Premium-платёж: payload premium:<plan>
    if let Some(plan) = base_payload.strip_prefix("premium:") {
        let url = format!("{}/premium/activate-by-telegram", api_base_url());
        let idem = uuid::Uuid::new_v5(&uuid::Uuid::NAMESPACE_URL, charge_id.as_bytes());
        let body = json!({
            "telegram_id": telegram_id,
            "plan": plan,
            "charge_id": charge_id,
            "idempotency_key": idem.to_string(),
        });
        let resp = client
            .post(&url)
            .header("X-Service-Key", service_key())
            .json(&body)
            .send()
            .await;
        match resp {
            Ok(r) if r.status().is_success() => {
                if let Some(rid) = &promo_redemption_id {
                    consume_promo_discount(&client, rid).await;
                }
                info!("premium {}: активирован для {} (charge {})", plan, telegram_id, charge_id);
                bot.send_message(
                    msg.chat.id,
                    "✅ Premium активирован! Корона в топе, комиссия рынка 3% и другие плюшки уже работают.\nОткрой Mini App.",
                )
                .send()
                .await?;
            }
            Ok(r) => {
                let status = r.status();
                let text = r.text().await.unwrap_or_default();
                error!("premium activate не прошёл {}: {}", status, text);
            }
            Err(e) => error!("premium activate ошибка: {e}"),
        }
        return Ok(());
    }

    let cr = base_payload
        .strip_prefix("cr:")
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(stars * 10);
    let charge_id = payment.telegram_payment_charge_id.clone();
    let telegram_id = msg.from().map(|u| u.id.0).unwrap_or(0);

    let url = format!("{}/balances/credit-by-telegram", api_base_url());
    // Детерминированный ключ идемпотентности из charge_id — повторная доставка апдейта не задвоит зачисление
    let idem = uuid::Uuid::new_v5(&uuid::Uuid::NAMESPACE_URL, charge_id.as_bytes());
    let body = json!({
        "telegram_id": telegram_id,
        "amount": cr,
        "description": format!("Пополнение звёздами: {}⭐ (charge {})", stars, charge_id),
        "idempotency_key": idem.to_string(),
        "reference_type": "stars_topup",
    });
    let resp = client
        .post(&url)
        .header("X-Service-Key", service_key())
        .json(&body)
        .send()
        .await;

    match resp {
        Ok(r) if r.status().is_success() => {
            if let Some(rid) = &promo_redemption_id {
                consume_promo_discount(&client, rid).await;
            }
            info!("оплата принята: {}⭐ → {} CR (charge {})", stars, cr, charge_id);
            bot.send_message(
                msg.chat.id,
                format!("✅ Зачислено {} CR. Удачных сделок!\nОткрой Mini App, чтобы увидеть баланс.", cr),
            )
            .send()
            .await?;
        }
        Ok(r) => {
            let status = r.status();
            let text = r.text().await.unwrap_or_default();
            error!("кредит после оплаты не прошёл {}: {}", status, text);
            bot.send_message(
                msg.chat.id,
                "Оплата принята, но зачисление задержалось. Напиши в /feedback — разберёмся.",
            )
            .send()
            .await?;
        }
        Err(e) => {
            error!("ошибка связи с бэкендом при зачислении: {e}");
        }
    }
    Ok(())
}


/// Регистрация реферала через бэкенд (сервисный ключ). Возвращает (награда инвайтеру, награда новому).
async fn process_referral(
    client: &Client,
    my_tg: i64,
    inviter_tg: i64,
    from: Option<&teloxide::types::User>,
) -> Result<(i64, i64), String> {
    let username = from.and_then(|u| u.username.clone());
    let first_name = from.map(|u| u.first_name.clone());
    let url = format!("{}/rewards/referral", api_base_url());
    let body = json!({
        "new_telegram_id": my_tg,
        "new_username": username,
        "new_first_name": first_name,
        "inviter_telegram_id": inviter_tg,
    });
    let resp = client
        .post(&url)
        .header("X-Service-Key", service_key())
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("сеть: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("бэкенд: {}", resp.status()));
    }
    let data: serde_json::Value = resp.json().await.map_err(|e| format!("ответ: {e}"))?;
    let inv = data["inviter_reward"].as_i64().unwrap_or(0);
    let op = data["opener_reward"].as_i64().unwrap_or(0);
    if inv == 0 && op == 0 {
        return Err("этот игрок уже был по чьей-то ссылке".to_string());
    }
    Ok((inv, op))
}

/// Обработчик команды /balance.
async fn cmd_balance(bot: Bot, msg: Message, client: Client) -> Result<(), teloxide::RequestError> {
    let telegram_id = msg.from().map(|u| u.id.0).unwrap_or(0);
    let url = format!(
        "{}/auth/balance-by-telegram?telegram_id={}",
        api_base_url(),
        telegram_id
    );

    match client.get(&url).send().await {
        Ok(resp) if resp.status().is_success() => {
            let data: BalanceResponse = resp.json().await.unwrap_or(BalanceResponse { cr: 0 });
            bot.send_message(msg.chat.id, format!("Ваш баланс: {} CR", data.cr))
                .send()
                .await?;
        }
        _ => {
            bot.send_message(msg.chat.id, "Не удалось получить баланс. Попробуйте позже.")
                .send()
                .await?;
        }
    }
    Ok(())
}

/// Обработчик команды /inventory.
async fn cmd_inventory(
    bot: Bot,
    msg: Message,
    client: Client,
) -> Result<(), teloxide::RequestError> {
    let telegram_id = msg.from().map(|u| u.id.0).unwrap_or(0);
    let url = format!(
        "{}/auth/inventory-by-telegram?telegram_id={}",
        api_base_url(),
        telegram_id
    );

    match client.get(&url).send().await {
        Ok(resp) if resp.status().is_success() => {
            let data: InventoryResponse = resp
                .json()
                .await
                .unwrap_or(InventoryResponse { items: Vec::new() });
            if data.items.is_empty() {
                bot.send_message(msg.chat.id, "Ваш инвентарь пуст.")
                    .send()
                    .await?;
            } else {
                let mut text = "Ваш инвентарь:\n".to_string();
                for item in data.items.iter().take(10) {
                    text.push_str(&format!("• {} ({})\n", item.name, item.rarity));
                }
                bot.send_message(msg.chat.id, text).send().await?;
            }
        }
        _ => {
            bot.send_message(
                msg.chat.id,
                "Не удалось получить инвентарь. Попробуйте позже.",
            )
            .send()
            .await?;
        }
    }
    Ok(())
}

/// Обработчик команды /market.
async fn cmd_market(bot: Bot, msg: Message) -> Result<(), teloxide::RequestError> {
    bot.send_message(
        msg.chat.id,
        "Рынок доступен в Mini App. Откройте игру для просмотра объявлений.",
    )
    .send()
    .await?;
    Ok(())
}

/// Обработчик команды /profile — профиль + прогресс коллекций ("карта для сбора").
async fn cmd_profile(bot: Bot, msg: Message, client: Client) -> Result<(), teloxide::RequestError> {
    let telegram_id = msg.from().map(|u| u.id.0).unwrap_or(0);
    let profile_url = format!(
        "{}/auth/profile-by-telegram?telegram_id={}",
        api_base_url(),
        telegram_id
    );
    let collections_url = format!(
        "{}/auth/collections-by-telegram?telegram_id={}",
        api_base_url(),
        telegram_id
    );

    let (profile, collections) = tokio::join!(
        client.get(&profile_url).send(),
        client.get(&collections_url).send()
    );

    let profile_text = match profile {
        Ok(resp) if resp.status().is_success() => {
            let data: ProfileResponse = resp
                .json()
                .await
                .unwrap_or(ProfileResponse {
                    level: 1,
                    xp: 0,
                    rep: 0,
                });
            format!("Уровень: {}\nXP: {}\nREP: {}", data.level, data.xp, data.rep)
        }
        _ => "Не удалось загрузить профиль. Попробуйте позже.".to_string(),
    };

    let mut collections_text = String::new();
    if let Ok(resp) = collections {
        if resp.status().is_success() {
            if let Ok(data) = resp.json::<CollectionsByTelegramResponse>().await {
                if !data.collections.is_empty() {
                    collections_text.push_str("\n\n🗺️ Коллекции (карта для сбора):\n");
                    for c in data.collections.iter().take(6) {
                        let mark = if c.reward_claimed {
                            "✅ получена"
                        } else if c.is_completed {
                            "⚡ готова к сбору"
                        } else {
                            "⏳ в сборе"
                        };
                        collections_text.push_str(&format!(
                            "• {} — {}/{} {}\n",
                            c.name, c.items_collected, c.items_total, mark
                        ));
                    }
                    let ready = data
                        .collections
                        .iter()
                        .filter(|c| c.is_completed && !c.reward_claimed)
                        .count();
                    if ready > 0 {
                        collections_text.push_str(&format!(
                            "\n🎁 Готов к получению наград: {} коллекций. Соберите в Mini App.",
                            ready
                        ));
                    }
                } else {
                    collections_text.push_str("\n\n🗺️ Коллекций пока нет — открывай предметы в Mini App, чтобы заполнять.");
                }
            }
        }
    }

    bot.send_message(
        msg.chat.id,
        format!("Ваш профиль:\n{}{}", profile_text, collections_text),
    )
    .send()
    .await?;
    Ok(())
}

/// Обработчик команды /streak — собрать награду за стрик входов через бота.
async fn cmd_streak(bot: Bot, msg: Message, client: Client) -> Result<(), teloxide::RequestError> {
    let telegram_id = msg.from().map(|u| u.id.0).unwrap_or(0);
    let url = format!(
        "{}/auth/streak-by-telegram?telegram_id={}",
        api_base_url(),
        telegram_id
    );

    match client.post(&url).send().await {
        Ok(resp) if resp.status().is_success() => {
            let data: StreakByTelegramResponse = resp
                .json()
                .await
                .unwrap_or(StreakByTelegramResponse {
                    streak: 0,
                    reward_cr: 0,
                });
            bot.send_message(
                msg.chat.id,
                format!(
                    "🎯 Стрик входов: день {}\n+{} CR за сегодня.\nЗаходи завтра — продолжишь серию!",
                    data.streak, data.reward_cr
                ),
            )
            .send()
            .await?;
        }
        Ok(resp) => {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            if status.as_u16() == 400 {
                bot.send_message(
                    msg.chat.id,
                    "Награда за сегодня уже получена — заходи завтра! 🌙",
                )
                .send()
                .await?;
            } else {
                error!("streak по telegram_id не прошёл {}: {}", status, text);
                bot.send_message(
                    msg.chat.id,
                    "Не удалось собрать стрик. Попробуйте позже.",
                )
                .send()
                .await?;
            }
        }
        Err(e) => {
            error!("ошибка связи с бэкендом при сборе страйка: {e}");
            bot.send_message(
                msg.chat.id,
                "Не удалось собрать стрик. Попробуйте позже.",
            )
            .send()
            .await?;
        }
    }
    Ok(())
}

/// Обработчик команды /top.
async fn cmd_top(bot: Bot, msg: Message, client: Client) -> Result<(), teloxide::RequestError> {
    let url = format!("{}/auth/leaderboard", api_base_url());
    match client.get(&url).send().await {
        Ok(resp) if resp.status().is_success() => {
            let data: Vec<LeaderboardEntry> = resp.json().await.unwrap_or(Vec::new());
            if data.is_empty() {
                bot.send_message(msg.chat.id, "Таблица лидеров пуста.")
                    .send()
                    .await?;
            } else {
                let mut text = "Таблица лидеров:\n".to_string();
                for (i, entry) in data.iter().enumerate().take(10) {
                    let name = entry.username.as_deref().unwrap_or("Игрок");
                    text.push_str(&format!(
                        "{}. {} — {} CR (уровень {})\n",
                        i + 1,
                        name,
                        entry.cr,
                        entry.level
                    ));
                }
                bot.send_message(msg.chat.id, text).send().await?;
            }
        }
        _ => {
            bot.send_message(
                msg.chat.id,
                "Не удалось получить таблицу лидеров. Попробуйте позже.",
            )
            .send()
            .await?;
        }
    }
    Ok(())
}

/// Меню Premium: инлайн-кнопки с планами (учитывает активную скидку по промокоду).
async fn premium_menu(bot: Bot, chat_id: ChatId, client: &Client, telegram_id: i64) -> Result<(), teloxide::RequestError> {
    let discount = fetch_active_discount(client, telegram_id).await;
    let buttons: Vec<Vec<InlineKeyboardButton>> = PREMIUM_PLANS
        .iter()
        .map(|(code, stars, label)| {
            if let Some((ref rid, _, pct)) = discount {
                let d_stars = apply_star_discount(*stars, pct);
                vec![InlineKeyboardButton::callback(
                    format!("Premium {} — {}⭐ (вместо {}⭐, -{}%)", plan_human(code), d_stars, stars, pct),
                    format!("premium:{}:{}:{}", code, d_stars, rid),
                )]
            } else {
                vec![InlineKeyboardButton::callback(*label, format!("premium:{}", code))]
            }
        })
        .collect();
    let markup = InlineKeyboardMarkup::new(buttons);
    let extra = if let Some((_, ref code, pct)) = discount {
        format!("\n\n🎟️ Активна скидка -{}% по промокоду {}!", pct, code)
    } else {
        String::new()
    };
    bot.send_message(
        chat_id,
        format!(
            "Premium MERCANT:\n\
             • Корона рядом с ником в топе\n\
             • Комиссия рынка 3% вместо 5%\n\
             • Титул Premium в профиле\n\
             • Будущие плюшки — раньше остальных\n\
             Выбери план — пришлю счёт:{}",
            extra
        ),
    )
    .reply_markup(markup)
    .send()
    .await?;
    Ok(())
}

/// Обработчик команды /promo <КОД>.
async fn cmd_promo(bot: Bot, msg: Message, args: &str, client: Client) -> Result<(), teloxide::RequestError> {
    let code = args.trim();
    if code.is_empty() {
        bot.send_message(msg.chat.id, "Использование: /promo КОД\nНапример: /promo MERCANT100")
            .send()
            .await?;
        return Ok(());
    }
    let telegram_id = msg.from().map(|u| u.id.0 as i64).unwrap_or(0);
    let url = format!("{}/promos/redeem-by-telegram", api_base_url());
    match client
        .post(&url)
        .header("X-Service-Key", service_key())
        .json(&json!({ "telegram_id": telegram_id, "code": code }))
        .send()
        .await
    {
        Ok(r) if r.status().is_success() => {
            let v: serde_json::Value = r.json().await.unwrap_or_default();
            let text = v.get("message").and_then(|x| x.as_str()).unwrap_or("Промокод активирован!");
            bot.send_message(msg.chat.id, format!("🎁 {}", text)).send().await?;
        }
        Ok(r) => {
            let v: serde_json::Value = r.json().await.unwrap_or_default();
            let err = v.get("error").and_then(|x| x.as_str()).unwrap_or("не удалось активировать промокод");
            bot.send_message(msg.chat.id, format!("⚠️ {}", err)).send().await?;
        }
        Err(_) => {
            bot.send_message(msg.chat.id, "Не удалось связаться с сервером. Попробуй позже.")
                .send()
                .await?;
        }
    }
    Ok(())
}

/// Обработчик команды /premium.
async fn cmd_premium(bot: Bot, msg: Message, client: Client) -> Result<(), teloxide::RequestError> {
    let tg = msg.from().map(|u| u.id.0 as i64).unwrap_or(0);
    premium_menu(bot, msg.chat.id, &client, tg).await
}

/// Обработчик команды /topup.
async fn cmd_topup(bot: Bot, msg: Message, client: Client) -> Result<(), teloxide::RequestError> {
    let tg = msg.from().map(|u| u.id.0 as i64).unwrap_or(0);
    topup_menu(bot, msg.chat.id, &client, tg).await
}

/// Обработчик команды /feedback.
async fn cmd_feedback(bot: Bot, msg: Message) -> Result<(), teloxide::RequestError> {
    bot.send_message(
        msg.chat.id,
        "Для отправки обратной связи используйте Mini App или напишите администратору.\n\
         Категории: предложения, идеи, советы, жалобы на игру, ошибки и баги.",
    )
    .send()
    .await?;
    Ok(())
}

/// Обработчик команды /help.
async fn cmd_help(bot: Bot, msg: Message) -> Result<(), teloxide::RequestError> {
    bot.send_message(msg.chat.id, COMMANDS_DESCRIPTIONS)
        .send()
        .await?;
    Ok(())
}

/// Обработчик неизвестных команд и сообщений.
async fn handle_unknown(bot: Bot, msg: Message) -> Result<(), teloxide::RequestError> {
    bot.send_message(
        msg.chat.id,
        "Неизвестная команда. Используйте /help для списка доступных команд.",
    )
    .send()
    .await?;
    Ok(())
}

/// Маршрутизация обычных сообщений: платежи, добавление в группу, команды, fallback.
async fn message_handler(bot: Bot, msg: Message, client: Client) -> Result<(), teloxide::RequestError> {
    // Успешная оплата звёздами — начисляем CR
    let payment = msg.successful_payment().cloned();
    if let Some(payment) = payment {
        return handle_successful_payment(bot, msg, client, payment).await;
    }

    // Приветствие при добавлении бота в групповой чат
    if let Some(members) = msg.new_chat_members() {
        let added_me = members
            .iter()
            .any(|u| u.is_bot && u.username.as_deref() == Some("mercanteebot"));
        if added_me {
            let kb = InlineKeyboardMarkup::new(vec![vec![InlineKeyboardButton::url(
                "🎮 Открыть MERCANT",
                "https://t.me/mercanteebot".parse().unwrap(),
            )]]);
            bot.send_message(
                msg.chat.id,
                "👋 Привет, чат! Я бот игры **MERCANT** — барахолка, кейсы, дуэли и контракты ГО.\n\n\
                 Можно играть прямо здесь, не выходя из беседы:\n\
                 • `/drop` — крутануть бесплатный чат-дроп (раз в 30 мин)\n\
                 • `/duel 100` — вызвать любого (или ответом друга) на дуэль на CR\n\
                 • `/steal` — ответом на сообщение попытаться стащить CR\n\
                 • `/flex` — похвастаться своим лучшим предметом и балансом\n\
                 • `/top` — таблица лидеров · `@mercanteebot` — поделиться профилем",
            )
            .reply_markup(kb)
            .send()
            .await?;
            return Ok(());
        }
    }

    let text_owned = msg.text().map(|t| t.to_string());
    if let Some(text) = text_owned {
        if let Some((cmd, args)) = parse_command(text.as_str()) {
            match cmd {
                "start" => cmd_start(bot, msg, args, client.clone()).await?,
                "drop" => {
                    if let Some(u) = msg.from() {
                        run_chat_drop(&bot, msg.chat.id, u, &client, false).await;
                    }
                }
                "duel" => cmd_duel(bot, msg, args, client.clone()).await?,
                "steal" => cmd_steal(bot, msg, client.clone()).await?,
                "flex" => cmd_flex(bot, msg, client.clone()).await?,
                "balance" => cmd_balance(bot, msg, client.clone()).await?,
                "inventory" => cmd_inventory(bot, msg, client).await?,
                "market" => cmd_market(bot, msg).await?,
                "profile" => cmd_profile(bot, msg, client).await?,
                "streak" => cmd_streak(bot, msg, client.clone()).await?,
                "promo" => cmd_promo(bot, msg, args, client.clone()).await?,
                "top" => cmd_top(bot, msg, client).await?,
                "topup" => cmd_topup(bot, msg, client.clone()).await?,
                "premium" => cmd_premium(bot, msg, client.clone()).await?,
                "feedback" => cmd_feedback(bot, msg).await?,
                "help" => cmd_help(bot, msg).await?,
                _ => {
                    if msg.chat.is_private() {
                        handle_unknown(bot, msg).await?;
                    }
                }
            }
            return Ok(());
        }
    }
    Ok(())
}

/// Обработчик inline-запросов (`@mercanteebot` в любом чате).
async fn inline_query_handler(_bot: Bot, q: InlineQuery, client: Client) -> Result<(), teloxide::RequestError> {
    let tg_id = q.from.id.0 as i64;
    let display_name = q
        .from
        .username
        .as_deref()
        .map(|u| format!("@{u}"))
        .unwrap_or_else(|| q.from.first_name.clone());

    let bal_url = format!("{}/auth/balance-by-telegram?telegram_id={}", api_base_url(), tg_id);
    let prof_url = format!("{}/auth/profile-by-telegram?telegram_id={}", api_base_url(), tg_id);
    let top_url = format!("{}/auth/leaderboard", api_base_url());

    let cr = match client.get(&bal_url).send().await {
        Ok(r) if r.status().is_success() => r.json::<BalanceResponse>().await.map(|b| b.cr).unwrap_or(0),
        _ => 0,
    };
    let prof = match client.get(&prof_url).send().await {
        Ok(r) if r.status().is_success() => r.json::<ProfileResponse>().await.ok(),
        _ => None,
    };
    let top: Vec<LeaderboardEntry> = match client.get(&top_url).send().await {
        Ok(r) if r.status().is_success() => r.json().await.unwrap_or_default(),
        _ => Vec::new(),
    };

    let ref_link = format!("https://t.me/mercanteebot?start=ref_{}", tg_id);
    let profile_card = if let Some(p) = prof {
        format!(
            "🏦 Профиль {} в MERCANT\n\n💰 Баланс: {} CR\n⭐ Уровень: {} ({} XP)\n🤝 Репутация: {}\n\nЗаходи по моей ссылке — получишь +500 CR на старт!",
            display_name, cr, p.level, p.xp, p.rep
        )
    } else {
        format!(
            "🎮 Играю в MERCANT — барахолка, кейсы, контракты ГО и мини-игры!\n\nЗаходи по моей ссылке — получишь +500 CR на старт!"
        )
    };

    let mut top_text = String::from("🏆 Топ-5 игроков MERCANT:\n\n");
    for (i, e) in top.iter().take(5).enumerate() {
        let name = e.username.as_deref().unwrap_or("Игрок");
        top_text.push_str(&format!("{}. {} — {} CR ({} ур.)\n", i + 1, name, e.cr, e.level));
    }
    if top.is_empty() {
        top_text.push_str("Пока пусто — стань первым!\n");
    }

    let results = json!([
        {
            "type": "article",
            "id": format!("profile_{}", tg_id),
            "title": "Поделиться моим профилем MERCANT",
            "description": format!("Баланс: {} CR · +500 CR другу по твоей ссылке", cr),
            "input_message_content": {
                "message_text": profile_card
            },
            "reply_markup": {
                "inline_keyboard": [[
                    { "text": "🎮 Играть в MERCANT (+500 CR)", "url": ref_link }
                ]]
            }
        },
        {
            "type": "article",
            "id": format!("top_{}", tg_id),
            "title": "Показать Топ-5 игроков MERCANT",
            "description": "Живой рейтинг игроков с кнопкой входа",
            "input_message_content": {
                "message_text": top_text
            },
            "reply_markup": {
                "inline_keyboard": [[
                    { "text": "🚀 Открыть MERCANT", "url": ref_link }
                ]]
            }
        }
    ]);

    let url = format!("https://api.telegram.org/bot{}/answerInlineQuery", bot_token());
    let body = json!({
        "inline_query_id": q.id,
        "results": results,
        "cache_time": 15,
        "is_personal": true
    });
    if let Err(e) = client.post(&url).json(&body).send().await {
        error!("answerInlineQuery ошибка: {e}");
    }
    Ok(())
}

/// Обработчик нажатий инлайн-кнопок.
async fn callback_handler(bot: Bot, q: CallbackQuery, client: Client) -> Result<(), teloxide::RequestError> {
    handle_topup_callback(bot, q, client).await
}

/// Обработчик pre-checkout: подтверждаем счёт до списания звёзд.
async fn pre_checkout_handler(bot: Bot, q: PreCheckoutQuery) -> Result<(), teloxide::RequestError> {
    let url = format!("https://api.telegram.org/bot{}/answerPreCheckoutQuery", bot_token());
    let body = json!({ "pre_checkout_query_id": q.id, "ok": true });
    if let Err(e) = Client::new().post(&url).json(&body).send().await {
        error!("answerPreCheckoutQuery ошибка: {e}");
    }
    Ok(())
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();
    info!("запуск Telegram-бота MERCANT");

    let bot = Bot::from_env();
    let client = Client::new();

    info!("бот инициализирован");

    let message_handler: UpdateHandler<teloxide::RequestError> =
        Update::filter_message().endpoint(message_handler);
    let callback_handler: UpdateHandler<teloxide::RequestError> =
        Update::filter_callback_query().endpoint(callback_handler);
    let pre_checkout_branch: UpdateHandler<teloxide::RequestError> =
        Update::filter_pre_checkout_query().endpoint(pre_checkout_handler);
    let inline_branch: UpdateHandler<teloxide::RequestError> =
        Update::filter_inline_query().endpoint(inline_query_handler);

    let schema = dptree::entry()
        .branch(message_handler)
        .branch(callback_handler)
        .branch(pre_checkout_branch)
        .branch(inline_branch);

    Dispatcher::builder(bot, schema)
        .dependencies(dptree::deps![client])
        .build()
        .dispatch()
        .await;
}

#[cfg(test)]
mod patch_test {
    // Патч teloxide-core активен только если вариант XTR существует
    #[test]
    fn currency_xtr_exists() {
        assert_eq!(format!("{:?}", teloxide::types::Currency::XTR), "XTR");
    }
}

#[cfg(test)]
mod parse_test {
    // Воспроизводим реальный pre_checkout_query от Telegram со звёздами
    #[test]
    fn pre_checkout_parses() {
        let raw = r#"{"update_id":1,"pre_checkout_query":{"id":"q1","from":{"id":8026042150,"is_bot":false,"first_name":"Test","username":"testuser","language_code":"ru"},"currency":"XTR","total_amount":5,"invoice_payload":"cr:50"}}"#;
        match serde_json::from_str::<teloxide::types::Update>(raw) {
            Ok(_) => println!("PARSE_OK"),
            Err(e) => panic!("PARSE_FAIL: {e}"),
        }
    }

    #[test]
    fn successful_payment_parses() {
        let raw = r#"{"update_id":2,"message":{"message_id":5,"date":1700000000,"chat":{"id":8026042150,"type":"private"},"from":{"id":8026042150,"is_bot":false,"first_name":"Test"},"successful_payment":{"currency":"XTR","total_amount":5,"invoice_payload":"cr:50","telegram_payment_charge_id":"chg1","provider_payment_charge_id":""}}}"#;
        match serde_json::from_str::<teloxide::types::Update>(raw) {
            Ok(_) => println!("PARSE_OK"),
            Err(e) => panic!("PARSE_FAIL: {e}"),
        }
    }

#[test]
    fn pre_checkout_with_null_order_info() {
        let raw = r#"{"update_id":3,"pre_checkout_query":{"id":"q1","from":{"id":8026042150,"is_bot":false,"first_name":"Test"},"currency":"XTR","total_amount":5,"invoice_payload":"cr:50","order_info":null,"shipping_option_id":null}}"#;
        match serde_json::from_str::<teloxide::types::Update>(raw) {
            Ok(_) => println!("PARSE_OK"),
            Err(e) => panic!("PARSE_FAIL: {e}"),
        }
    }
}

#[cfg(test)]
mod real_payload_test {
    // Точный payload из прод-перехвата 2026-11-21 (update_id 540235775)
    #[test]
    fn real_captured_pre_checkout_parses() {
        let raw = r#"{"update_id": 540235775, "pre_checkout_query": {"id": "6801472441672811852", "from": {"id": 8026042150, "is_bot": false, "first_name": "Кодер на Расте", "last_name": "Ныне \"🎣Андрей Быков🎣\"", "username": "G8vn8smasl8m", "language_code": "ru"}, "currency": "XTR", "total_amount": 5, "invoice_payload": "cr:50"}}"#;
        match serde_json::from_str::<teloxide::types::Update>(raw) {
            Ok(_) => println!("PARSE_OK"),
            Err(e) => panic!("PARSE_FAIL: {e}"),
        }
    }
}
