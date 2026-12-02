//! Игровые механики для групповых чатов Telegram (вызывает бот через X-Service-Key).
//! Авто-регистрирует участников группы при первом действии, чтобы играть можно было сразу в переписке.

use crate::errors::AppError;
use crate::services::balances::{credit_balance, require_service_key, CreditRequest};
use crate::AppState;
use axum::http::HeaderMap;
use axum::{extract::State, Json};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

fn rng_u64() -> u64 {
    let b = Uuid::new_v4();
    let bytes = b.as_bytes();
    u64::from_le_bytes([
        bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
    ])
}

fn rng_usize(max: usize) -> usize {
    (rng_u64() % max as u64) as usize
}

fn rng_bool(pct: u8) -> bool {
    (rng_u64() % 100) < pct as u64
}

const STARTING_CAPITAL_CR: i64 = 1500;

#[derive(Debug, Deserialize)]
pub struct TgActor {
    pub telegram_id: i64,
    pub username: Option<String>,
    pub first_name: Option<String>,
}

/// Находит пользователя по telegram_id или создаёт на лету со стартовым балансом 1500 CR.
async fn ensure_tg_user(state: &AppState, actor: &TgActor) -> Result<(Uuid, bool), AppError> {
    if actor.telegram_id <= 0 {
        return Err(AppError::BadRequest("некорректный telegram_id".to_string()));
    }
    let existing: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM users WHERE telegram_id = $1")
        .bind(actor.telegram_id)
        .fetch_optional(&state.db)
        .await
        .map_err(AppError::Database)?;

    let mut newly_created = false;
    let user_id = match existing {
        Some((uid,)) => {
            sqlx::query(
                "UPDATE users SET username = COALESCE($2, username), first_name = COALESCE($3, first_name), last_seen_at = now() WHERE id = $1",
            )
            .bind(uid)
            .bind(&actor.username)
            .bind(&actor.first_name)
            .execute(&state.db)
            .await
            .map_err(AppError::Database)?;
            uid
        }
        None => {
            newly_created = true;
            let uid = Uuid::new_v4();
            sqlx::query(
                "INSERT INTO users (id, telegram_id, username, first_name, is_bot) VALUES ($1, $2, $3, $4, false)",
            )
            .bind(uid)
            .bind(actor.telegram_id)
            .bind(&actor.username)
            .bind(&actor.first_name)
            .execute(&state.db)
            .await
            .map_err(AppError::Database)?;
            uid
        }
    };

    sqlx::query(
        "INSERT INTO user_profiles (user_id, level, xp, rep) SELECT $1, 1, 0, 0 WHERE NOT EXISTS (SELECT 1 FROM user_profiles WHERE user_id = $1)",
    )
    .bind(user_id)
    .execute(&state.db)
    .await
    .map_err(AppError::Database)?;

    sqlx::query(
        "INSERT INTO balances (user_id, cr) SELECT $1, 0 WHERE NOT EXISTS (SELECT 1 FROM balances WHERE user_id = $1)",
    )
    .bind(user_id)
    .execute(&state.db)
    .await
    .map_err(AppError::Database)?;

    if newly_created {
        credit_balance(
            state,
            CreditRequest {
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

    Ok((user_id, newly_created))
}

#[derive(Debug, Serialize)]
pub struct ChatDropResult {
    pub ok: bool,
    pub cooldown_sec: i64,
    pub is_new: bool,
    pub kind: String,
    pub item_name: Option<String>,
    pub item_rarity: Option<String>,
    pub item_price: i64,
    pub cr_gained: i64,
    pub balance: i64,
}

/// POST /chat/drop — бесплатный чат-дроп (КД 30 минут, атомарно с FOR UPDATE).
pub async fn chat_drop_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<TgActor>,
) -> Result<Json<ChatDropResult>, AppError> {
    require_service_key(&headers)?;
    let (user_id, is_new) = ensure_tg_user(&state, &req).await?;

    let mut tx = state.db.begin().await.map_err(AppError::Database)?;
    let bal: i64 = sqlx::query_scalar("SELECT cr FROM balances WHERE user_id = $1 FOR UPDATE")
        .bind(user_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(AppError::Database)?;

    let rem: Option<(i64,)> = sqlx::query_as(
        "SELECT GREATEST(0, EXTRACT(EPOCH FROM (created_at + interval '30 minutes' - now()))::BIGINT) \
         FROM transactions WHERE user_id = $1 AND reference_type = 'chat_drop' AND created_at > now() - interval '30 minutes' \
         ORDER BY created_at DESC LIMIT 1",
    )
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    if let Some((sec,)) = rem {
        if sec > 0 {
            return Ok(Json(ChatDropResult {
                ok: false,
                cooldown_sec: sec,
                is_new,
                kind: "cooldown".to_string(),
                item_name: None,
                item_rarity: None,
                item_price: 0,
                cr_gained: 0,
                balance: bal,
            }));
        }
    }

    let roll = rng_usize(100) as u8;
    if roll < 35 {
        let tier_roll = rng_usize(100) as u8;
        let rarity = if tier_roll < 55 {
            "common"
        } else if tier_roll < 83 {
            "uncommon"
        } else if tier_roll < 96 {
            "rare"
        } else {
            "epic"
        };

        let item: Option<(Uuid, String, String, i64)> = sqlx::query_as(
            "SELECT id, name, rarity, base_price FROM items WHERE is_active = true AND rarity = $1 ORDER BY random() LIMIT 1",
        )
        .bind(rarity)
        .fetch_optional(&mut *tx)
        .await
        .map_err(AppError::Database)?;

        if let Some((item_id, name, rar, price)) = item {
            sqlx::query(
                "INSERT INTO item_instances (item_id, owner_id, condition, acquired_from) VALUES ($1, $2, 'new', 'chat_drop')",
            )
            .bind(item_id)
            .bind(user_id)
            .execute(&mut *tx)
            .await
            .map_err(AppError::Database)?;

            sqlx::query(
                "INSERT INTO transactions (id, user_id, type, amount, balance_after, idempotency_key, reference_type, description) \
                 VALUES (gen_random_uuid(), $1, 'reward', 0, $2, $3, 'chat_drop', $4)",
            )
            .bind(user_id)
            .bind(bal)
            .bind(Uuid::new_v4())
            .bind(format!("Чат-дроп: {}", name))
            .execute(&mut *tx)
            .await
            .map_err(AppError::Database)?;

            tx.commit().await.map_err(AppError::Database)?;

            return Ok(Json(ChatDropResult {
                ok: true,
                cooldown_sec: 0,
                is_new,
                kind: "item".to_string(),
                item_name: Some(name),
                item_rarity: Some(rar),
                item_price: price,
                cr_gained: 0,
                balance: bal,
            }));
        }
    }

    let cr_gained = if roll < 90 {
        let opts = [75, 100, 150, 200, 250, 350, 450];
        opts[rng_usize(opts.len())]
    } else {
        25
    };

    let new_bal: i64 = sqlx::query_scalar(
        "UPDATE balances SET cr = cr + $2, updated_at = now() WHERE user_id = $1 RETURNING cr",
    )
    .bind(user_id)
    .bind(cr_gained)
    .fetch_one(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    sqlx::query(
        "INSERT INTO transactions (id, user_id, type, amount, balance_after, idempotency_key, reference_type, description) \
         VALUES (gen_random_uuid(), $1, 'reward', $2, $3, $4, 'chat_drop', $5)",
    )
    .bind(user_id)
    .bind(cr_gained)
    .bind(new_bal)
    .bind(Uuid::new_v4())
    .bind(format!("Чат-дроп: +{} CR", cr_gained))
    .execute(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    tx.commit().await.map_err(AppError::Database)?;

    Ok(Json(ChatDropResult {
        ok: true,
        cooldown_sec: 0,
        is_new,
        kind: if roll < 90 { "cr" } else { "junk" }.to_string(),
        item_name: None,
        item_rarity: None,
        item_price: 0,
        cr_gained,
        balance: new_bal,
    }))
}

#[derive(Debug, Deserialize)]
pub struct ChatDuelRequest {
    pub challenger: TgActor,
    pub opponent: TgActor,
    pub stake: i64,
}

#[derive(Debug, Serialize)]
pub struct ChatDuelResult {
    pub winner_tg: i64,
    pub loser_tg: i64,
    pub stake: i64,
    pub winner_balance: i64,
    pub loser_balance: i64,
}

/// POST /chat/duel — дуэль 1 на 1 в групповом чате на CR.
pub async fn chat_duel_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<ChatDuelRequest>,
) -> Result<Json<ChatDuelResult>, AppError> {
    require_service_key(&headers)?;
    if !(10..=100_000).contains(&req.stake) {
        return Err(AppError::BadRequest(
            "ставка дуэли должна быть от 10 до 100 000 CR".to_string(),
        ));
    }
    if req.challenger.telegram_id == req.opponent.telegram_id {
        return Err(AppError::BadRequest("нельзя вызвать самого себя".to_string()));
    }

    let (u1, _) = ensure_tg_user(&state, &req.challenger).await?;
    let (u2, _) = ensure_tg_user(&state, &req.opponent).await?;

    let (first, second) = if u1 < u2 { (u1, u2) } else { (u2, u1) };

    let mut tx = state.db.begin().await.map_err(AppError::Database)?;
    let rows: Vec<(Uuid, i64)> = sqlx::query_as(
        "SELECT user_id, cr FROM balances WHERE user_id IN ($1, $2) ORDER BY user_id FOR UPDATE",
    )
    .bind(first)
    .bind(second)
    .fetch_all(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    let bal1 = rows.iter().find(|(id, _)| *id == u1).map(|(_, b)| *b).unwrap_or(0);
    let bal2 = rows.iter().find(|(id, _)| *id == u2).map(|(_, b)| *b).unwrap_or(0);

    if bal1 < req.stake {
        return Err(AppError::BadRequest(format!(
            "у вызывающего недостаточно CR (баланс: {} CR, нужно: {} CR)",
            bal1, req.stake
        )));
    }
    if bal2 < req.stake {
        return Err(AppError::BadRequest(format!(
            "у соперника недостаточно CR (баланс: {} CR, нужно: {} CR)",
            bal2, req.stake
        )));
    }

    let challenger_wins: bool = rng_bool(50);
    let (w_id, w_tg, w_bal, l_id, l_tg, l_bal) = if challenger_wins {
        (u1, req.challenger.telegram_id, bal1 + req.stake, u2, req.opponent.telegram_id, bal2 - req.stake)
    } else {
        (u2, req.opponent.telegram_id, bal2 + req.stake, u1, req.challenger.telegram_id, bal1 - req.stake)
    };

    sqlx::query("UPDATE balances SET cr = $2, updated_at = now() WHERE user_id = $1")
        .bind(w_id)
        .bind(w_bal)
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)?;

    sqlx::query("UPDATE balances SET cr = $2, updated_at = now() WHERE user_id = $1")
        .bind(l_id)
        .bind(l_bal)
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)?;

    sqlx::query(
        "INSERT INTO transactions (id, user_id, type, amount, balance_after, idempotency_key, reference_type, description) \
         VALUES (gen_random_uuid(), $1, 'reward', $2, $3, $4, 'chat_duel', $5)",
    )
    .bind(w_id)
    .bind(req.stake)
    .bind(w_bal)
    .bind(Uuid::new_v4())
    .bind(format!("Победа в чат-дуэли (+{} CR)", req.stake))
    .execute(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    sqlx::query(
        "INSERT INTO transactions (id, user_id, type, amount, balance_after, idempotency_key, reference_type, description) \
         VALUES (gen_random_uuid(), $1, 'spend', $2, $3, $4, 'chat_duel', $5)",
    )
    .bind(l_id)
    .bind(-req.stake)
    .bind(l_bal)
    .bind(Uuid::new_v4())
    .bind(format!("Проигрыш в чат-дуэли (-{} CR)", req.stake))
    .execute(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    tx.commit().await.map_err(AppError::Database)?;

    Ok(Json(ChatDuelResult {
        winner_tg: w_tg,
        loser_tg: l_tg,
        stake: req.stake,
        winner_balance: w_bal,
        loser_balance: l_bal,
    }))
}

#[derive(Debug, Deserialize)]
pub struct ChatStealRequest {
    pub thief: TgActor,
    pub victim: TgActor,
}

#[derive(Debug, Serialize)]
pub struct ChatStealResult {
    pub ok: bool,
    pub cooldown_sec: i64,
    pub success: bool,
    pub amount: i64,
    pub thief_balance: i64,
    pub victim_balance: i64,
}

/// POST /chat/steal — карманная кража в чате (КД 20 минут, шанс 40%).
pub async fn chat_steal_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<ChatStealRequest>,
) -> Result<Json<ChatStealResult>, AppError> {
    require_service_key(&headers)?;
    if req.thief.telegram_id == req.victim.telegram_id {
        return Err(AppError::BadRequest("нельзя обворовать самого себя".to_string()));
    }

    let (thief_id, _) = ensure_tg_user(&state, &req.thief).await?;
    let (victim_id, _) = ensure_tg_user(&state, &req.victim).await?;

    let (first, second) = if thief_id < victim_id {
        (thief_id, victim_id)
    } else {
        (victim_id, thief_id)
    };
    let mut tx = state.db.begin().await.map_err(AppError::Database)?;
    let rows: Vec<(Uuid, i64)> = sqlx::query_as(
        "SELECT user_id, cr FROM balances WHERE user_id IN ($1, $2) ORDER BY user_id FOR UPDATE",
    )
    .bind(first)
    .bind(second)
    .fetch_all(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    let rem: Option<(i64,)> = sqlx::query_as(
        "SELECT GREATEST(0, EXTRACT(EPOCH FROM (created_at + interval '20 minutes' - now()))::BIGINT) \
         FROM transactions WHERE user_id = $1 AND reference_type = 'chat_steal' AND created_at > now() - interval '20 minutes' \
         ORDER BY created_at DESC LIMIT 1",
    )
    .bind(thief_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    if let Some((sec,)) = rem {
        if sec > 0 {
            return Ok(Json(ChatStealResult {
                ok: false,
                cooldown_sec: sec,
                success: false,
                amount: 0,
                thief_balance: 0,
                victim_balance: 0,
            }));
        }
    }

    let thief_cr = rows.iter().find(|(id, _)| *id == thief_id).map(|(_, b)| *b).unwrap_or(0);
    let victim_cr = rows.iter().find(|(id, _)| *id == victim_id).map(|(_, b)| *b).unwrap_or(0);

    if victim_cr < 50 {
        return Err(AppError::BadRequest("у цели почти пустые карманы (< 50 CR)".to_string()));
    }
    if thief_cr < 50 {
        return Err(AppError::BadRequest("нужно минимум 50 CR на случай штрафа".to_string()));
    }

    let success = rng_bool(40);
    let (amount, new_thief, new_victim) = if success {
        let pct = (5 + rng_usize(8)) as f64 / 100.0;
        let stolen = ((victim_cr as f64 * pct).round() as i64).clamp(20, 300).min(victim_cr);
        (stolen, thief_cr + stolen, victim_cr - stolen)
    } else {
        let fine = 50.min(thief_cr);
        (fine, thief_cr - fine, victim_cr + fine)
    };

    sqlx::query("UPDATE balances SET cr = $2, updated_at = now() WHERE user_id = $1")
        .bind(thief_id)
        .bind(new_thief)
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)?;

    sqlx::query("UPDATE balances SET cr = $2, updated_at = now() WHERE user_id = $1")
        .bind(victim_id)
        .bind(new_victim)
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)?;

    sqlx::query(
        "INSERT INTO transactions (id, user_id, type, amount, balance_after, idempotency_key, reference_type, description) \
         VALUES (gen_random_uuid(), $1, $2, $3, $4, $5, 'chat_steal', $6)",
    )
    .bind(thief_id)
    .bind(if success { "reward" } else { "spend" })
    .bind(if success { amount } else { -amount })
    .bind(new_thief)
    .bind(Uuid::new_v4())
    .bind(if success {
        format!("Удачная кража в чате (+{} CR)", amount)
    } else {
        format!("Штраф за неудачную кражу (-{} CR)", amount)
    })
    .execute(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    tx.commit().await.map_err(AppError::Database)?;

    Ok(Json(ChatStealResult {
        ok: true,
        cooldown_sec: 0,
        success,
        amount,
        thief_balance: new_thief,
        victim_balance: new_victim,
    }))
}

#[derive(Debug, Serialize)]
pub struct ChatFlexResult {
    pub balance: i64,
    pub level: i32,
    pub rep: i64,
    pub is_premium: bool,
    pub items_count: i64,
    pub top_item_name: Option<String>,
    pub top_item_rarity: Option<String>,
    pub top_item_price: i64,
}

/// POST /chat/flex — карточка игрока для хвастовства в чате.
pub async fn chat_flex_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<TgActor>,
) -> Result<Json<ChatFlexResult>, AppError> {
    require_service_key(&headers)?;
    let (user_id, _) = ensure_tg_user(&state, &req).await?;

    let bal: i64 = sqlx::query_scalar("SELECT cr FROM balances WHERE user_id = $1")
        .bind(user_id)
        .fetch_one(&state.db)
        .await
        .map_err(AppError::Database)?;

    let prof: (i32, i64, bool) = sqlx::query_as(
        "SELECT (1 + COALESCE(xp, 0) / 100)::INTEGER, COALESCE(rep, 0)::BIGINT, (premium_until IS NOT NULL AND premium_until > now()) \
         FROM user_profiles WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_one(&state.db)
    .await
    .map_err(AppError::Database)?;

    let items_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM item_instances WHERE owner_id = $1")
        .bind(user_id)
        .fetch_one(&state.db)
        .await
        .map_err(AppError::Database)?;

    let top_item: Option<(String, String, i64)> = sqlx::query_as(
        "SELECT i.name, i.rarity, i.base_price \
         FROM item_instances ii JOIN items i ON i.id = ii.item_id \
         WHERE ii.owner_id = $1 \
         ORDER BY CASE i.rarity \
             WHEN 'mythic' THEN 6 WHEN 'legendary' THEN 5 WHEN 'epic' THEN 4 \
             WHEN 'rare' THEN 3 WHEN 'uncommon' THEN 2 ELSE 1 END DESC, i.base_price DESC \
         LIMIT 1",
    )
    .bind(user_id)
    .fetch_optional(&state.db)
    .await
    .map_err(AppError::Database)?;

    Ok(Json(ChatFlexResult {
        balance: bal,
        level: prof.0,
        rep: prof.1,
        is_premium: prof.2,
        items_count,
        top_item_name: top_item.as_ref().map(|t| t.0.clone()),
        top_item_rarity: top_item.as_ref().map(|t| t.1.clone()),
        top_item_price: top_item.map(|t| t.2).unwrap_or(0),
    }))
}
