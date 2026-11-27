//! Кейсы с ключами, контракты NPC и кланы/синдикаты.

use crate::auth;
use crate::errors::AppError;
use crate::services::balances::{credit_in_tx, debit_in_tx, CreditRequest, DebitRequest};
use crate::AppState;
use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::Json;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

pub const KEY_PRICE_CR: i64 = 1500;
pub const CLAN_CREATE_COST_CR: i64 = 3000;

// ===================== 1. КЕЙСЫ И КЛЮЧИ =====================

#[derive(Debug, Serialize, FromRow)]
pub struct CaseDef {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub description: String,
    pub price_cr: i64,
    pub key_cost: i32,
    pub min_rarity: String,
}

#[derive(Debug, Serialize, FromRow)]
pub struct CaseOpeningRow {
    pub id: Uuid,
    pub case_code: String,
    pub item_name: String,
    pub rarity: String,
    pub used_key: bool,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Serialize)]
pub struct CasesOverview {
    pub keys: i32,
    pub key_price_cr: i64,
    pub cases: Vec<CaseDef>,
    pub recent: Vec<CaseOpeningRow>,
}

pub async fn get_cases_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<CasesOverview>, AppError> {
    let user_id = auth::user_from_header(&state, &headers).await?;

    let keys: i32 = sqlx::query_scalar(
        "SELECT COALESCE(case_keys, 0) FROM user_profiles WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_optional(&state.db)
    .await
    .map_err(AppError::Database)?
    .unwrap_or(0);

    let cases: Vec<CaseDef> = sqlx::query_as(
        "SELECT id, code, name, description, price_cr, key_cost, min_rarity FROM cases ORDER BY sort_order ASC",
    )
    .fetch_all(&state.db)
    .await
    .map_err(AppError::Database)?;

    let recent: Vec<CaseOpeningRow> = sqlx::query_as(
        "SELECT co.id, co.case_code, i.name AS item_name, co.rarity, co.used_key, co.created_at \
         FROM case_openings co JOIN items i ON i.id = co.item_id \
         WHERE co.user_id = $1 ORDER BY co.created_at DESC LIMIT 10",
    )
    .bind(user_id)
    .fetch_all(&state.db)
    .await
    .map_err(AppError::Database)?;

    Ok(Json(CasesOverview {
        keys,
        key_price_cr: KEY_PRICE_CR,
        cases,
        recent,
    }))
}

#[derive(Debug, Deserialize)]
pub struct BuyKeyRequest {
    #[serde(default = "default_one")]
    pub count: i32,
}
fn default_one() -> i32 {
    1
}

#[derive(Debug, Serialize)]
pub struct BuyKeyResult {
    pub keys: i32,
    pub balance_after: i64,
}

pub async fn buy_key_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<BuyKeyRequest>,
) -> Result<Json<BuyKeyResult>, AppError> {
    let user_id = auth::user_from_header(&state, &headers).await?;
    let count = req.count.clamp(1, 20);
    let cost = KEY_PRICE_CR * (count as i64);

    let mut tx = state.db.begin().await.map_err(AppError::Database)?;
    let bal = debit_in_tx(
        &mut tx,
        DebitRequest {
            user_id,
            amount: cost,
            description: format!("Покупка ключей от кейсов ({} шт.)", count),
            idempotency_key: Some(Uuid::new_v4()),
            reference_type: Some("case_key".to_string()),
            reference_id: None,
        },
    )
    .await?;

    let keys: i32 = sqlx::query_scalar(
        "UPDATE user_profiles SET case_keys = case_keys + $2 WHERE user_id = $1 RETURNING case_keys",
    )
    .bind(user_id)
    .bind(count)
    .fetch_one(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    tx.commit().await.map_err(AppError::Database)?;

    Ok(Json(BuyKeyResult {
        keys,
        balance_after: bal.cr,
    }))
}

#[derive(Debug, Deserialize)]
pub struct OpenCaseRequest {
    #[serde(default)]
    pub use_key: bool,
}

#[derive(Debug, Serialize)]
pub struct OpenCaseResult {
    pub item_instance_id: Uuid,
    pub item_id: Uuid,
    pub item_name: String,
    pub rarity: String,
    pub is_limited: bool,
    pub used_key: bool,
    pub keys_after: i32,
    pub balance_after: i64,
}

/// Взвешенный выбор редкости в зависимости от типа кейса.
pub fn roll_case_rarity(code: &str, roll_pct: f64) -> &'static str {
    match code {
        "bunker_safe" => {
            if roll_pct < 3.0 {
                "legendary"
            } else if roll_pct < 18.0 {
                "epic"
            } else if roll_pct < 55.0 {
                "rare"
            } else {
                "uncommon"
            }
        }
        "imperial" => {
            if roll_pct < 8.0 {
                "legendary"
            } else if roll_pct < 38.0 {
                "epic"
            } else {
                "rare"
            }
        }
        _ => {
            if roll_pct < 1.0 {
                "legendary"
            } else if roll_pct < 6.0 {
                "epic"
            } else if roll_pct < 24.0 {
                "rare"
            } else if roll_pct < 58.0 {
                "uncommon"
            } else {
                "common"
            }
        }
    }
}

pub async fn open_case_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(code): Path<String>,
    Json(req): Json<OpenCaseRequest>,
) -> Result<Json<OpenCaseResult>, AppError> {
    let user_id = auth::user_from_header(&state, &headers).await?;
    let mut tx = state.db.begin().await.map_err(AppError::Database)?;

    let def: Option<(String, i64, i32)> = sqlx::query_as(
        "SELECT name, price_cr, key_cost FROM cases WHERE code = $1",
    )
    .bind(&code)
    .fetch_optional(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    let (case_name, price_cr, key_cost) = def
        .ok_or_else(|| AppError::NotFound("такой кейс не найден".to_string()))?;

    let mut keys_after: i32 = sqlx::query_scalar(
        "SELECT case_keys FROM user_profiles WHERE user_id = $1 FOR UPDATE",
    )
    .bind(user_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    let balance_after: i64;
    let paid_cr: i64;

    if req.use_key {
        if keys_after < key_cost {
            return Err(AppError::BadRequest(format!(
                "не хватает ключей: нужно {} (у тебя {})",
                key_cost, keys_after
            )));
        }
        keys_after = sqlx::query_scalar(
            "UPDATE user_profiles SET case_keys = case_keys - $2 WHERE user_id = $1 RETURNING case_keys",
        )
        .bind(user_id)
        .bind(key_cost)
        .fetch_one(&mut *tx)
        .await
        .map_err(AppError::Database)?;
        paid_cr = 0;
        balance_after = sqlx::query_scalar("SELECT cr FROM balances WHERE user_id = $1")
            .bind(user_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(AppError::Database)?;
    } else {
        paid_cr = price_cr;
        balance_after = debit_in_tx(
            &mut tx,
            DebitRequest {
                user_id,
                amount: price_cr,
                description: format!("Открытие кейса «{}»", case_name),
                idempotency_key: Some(Uuid::new_v4()),
                reference_type: Some("case_open".to_string()),
                reference_id: None,
            },
        )
        .await?
        .cr;
    }

    let roll: f64 = sqlx::query_scalar("SELECT random() * 100.0")
        .fetch_one(&mut *tx)
        .await
        .map_err(AppError::Database)?;
    let rarity = roll_case_rarity(&code, roll);

    let picked: Option<(Uuid, String, String, bool)> = sqlx::query_as(
        "SELECT id, name, rarity, (available_until IS NOT NULL) AS is_limited \
         FROM items \
         WHERE is_active = true AND (available_until IS NULL OR available_until > now()) AND rarity = $1 \
         ORDER BY random() LIMIT 1",
    )
    .bind(rarity)
    .fetch_optional(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    let (item_id, item_name, item_rarity, is_limited) = picked.ok_or_else(|| {
        AppError::Internal("в каталоге не найдено подходящих предметов".to_string())
    })?;

    let instance_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO item_instances (id, item_id, owner_id, condition, acquired_from) \
         VALUES ($1, $2, $3, 'mint', $4)",
    )
    .bind(instance_id)
    .bind(item_id)
    .bind(user_id)
    .bind(format!("Кейс «{}»", case_name))
    .execute(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    sqlx::query(
        "INSERT INTO case_openings (user_id, case_code, item_id, rarity, used_key, paid_cr) \
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(user_id)
    .bind(&code)
    .bind(item_id)
    .bind(&item_rarity)
    .bind(req.use_key)
    .bind(paid_cr)
    .execute(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    tx.commit().await.map_err(AppError::Database)?;
    crate::services::userstats::bump(
        &state,
        user_id,
        crate::services::userstats::keys::ITEMS_ACQUIRED,
        1,
    )
    .await;

    Ok(Json(OpenCaseResult {
        item_instance_id: instance_id,
        item_id,
        item_name,
        rarity: item_rarity,
        is_limited,
        used_key: req.use_key,
        keys_after,
        balance_after,
    }))
}

// ===================== 2. КОНТРАКТЫ NPC =====================

#[derive(Debug, Serialize)]
pub struct ContractView {
    pub id: Uuid,
    pub npc_name: String,
    pub title: String,
    pub description: String,
    pub required_item_id: Uuid,
    pub required_item_name: String,
    pub required_item_rarity: String,
    pub required_qty: i32,
    pub owned_qty: i64,
    pub reward_cr: i64,
    pub reward_xp: i64,
    pub reward_keys: i32,
    pub expires_at: chrono::DateTime<chrono::Utc>,
    pub completed: bool,
}

const CONTRACT_NPCS: [&str; 4] = [
    "Сергей Антиквар",
    "Иван Купец",
    "Марина Барахолка",
    "Штаб ГО",
];

async fn ensure_active_contracts(state: &AppState) -> Result<(), AppError> {
    let active: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM npc_contracts WHERE expires_at > now()",
    )
    .fetch_one(&state.db)
    .await
    .map_err(AppError::Database)?;

    if active >= 3 {
        return Ok(());
    }

    let need = (3 - active).max(0);
    let picked: Vec<(Uuid, String, String, i64)> = sqlx::query_as(
        "SELECT id, name, rarity, base_price FROM items \
         WHERE is_active = true AND rarity IN ('common', 'uncommon', 'rare') \
           AND id NOT IN (SELECT required_item_id FROM npc_contracts WHERE expires_at > now()) \
         ORDER BY random() LIMIT $1",
    )
    .bind(need)
    .fetch_all(&state.db)
    .await
    .map_err(AppError::Database)?;

    for (idx, (item_id, name, rarity, base_price)) in picked.into_iter().enumerate() {
        let qty = if rarity == "common" { 2 } else { 1 };
        let raw_cr = (base_price.max(200) * (qty as i64) * 145) / 100;
        let reward_cr = ((raw_cr + 25) / 50 * 50).max(500);
        let reward_xp = if rarity == "rare" { 250 } else if rarity == "uncommon" { 160 } else { 110 };
        let npc = CONTRACT_NPCS[idx % CONTRACT_NPCS.len()];
        let title = format!("Срочный заказ: {} ×{}", name, qty);
        let desc = format!("Доставь {} ({} шт.) для {} — оплата выше рыночной + ключ от кейса.", name, qty, npc);

        sqlx::query(
            "INSERT INTO npc_contracts (npc_name, title, description, required_item_id, required_qty, reward_cr, reward_xp, reward_keys, expires_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, 1, now() + interval '24 hours')",
        )
        .bind(npc)
        .bind(title)
        .bind(desc)
        .bind(item_id)
        .bind(qty)
        .bind(reward_cr)
        .bind(reward_xp)
        .execute(&state.db)
        .await
        .map_err(AppError::Database)?;
    }

    Ok(())
}

pub async fn list_contracts_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<ContractView>>, AppError> {
    let user_id = auth::user_from_header(&state, &headers).await?;
    ensure_active_contracts(&state).await?;

    let rows: Vec<(
        Uuid, String, String, String, Uuid, String, String, i32, i64, i64, i32, chrono::DateTime<chrono::Utc>, bool, i64,
    )> = sqlx::query_as(
        "SELECT c.id, c.npc_name, c.title, c.description, c.required_item_id, \
                i.name, i.rarity, c.required_qty, c.reward_cr, c.reward_xp, c.reward_keys, c.expires_at, \
                EXISTS(SELECT 1 FROM user_contract_completions u WHERE u.user_id = $1 AND u.contract_id = c.id) AS completed, \
                (SELECT count(*) FROM item_instances ii WHERE ii.owner_id = $1 AND ii.item_id = c.required_item_id AND ii.is_listed = false AND ii.is_locked = false AND ii.listing_id IS NULL) AS owned_qty \
         FROM npc_contracts c \
         JOIN items i ON i.id = c.required_item_id \
         WHERE c.expires_at > now() \
         ORDER BY completed ASC, c.expires_at ASC",
    )
    .bind(user_id)
    .fetch_all(&state.db)
    .await
    .map_err(AppError::Database)?;

    let out = rows
        .into_iter()
        .map(|r| ContractView {
            id: r.0,
            npc_name: r.1,
            title: r.2,
            description: r.3,
            required_item_id: r.4,
            required_item_name: r.5,
            required_item_rarity: r.6,
            required_qty: r.7,
            owned_qty: r.13,
            reward_cr: r.8,
            reward_xp: r.9,
            reward_keys: r.10,
            expires_at: r.11,
            completed: r.12,
        })
        .collect();

    Ok(Json(out))
}

#[derive(Debug, Serialize)]
pub struct FulfillContractResult {
    pub reward_cr: i64,
    pub reward_xp: i64,
    pub reward_keys: i32,
    pub balance_after: i64,
    pub keys_after: i32,
}

pub async fn fulfill_contract_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(contract_id): Path<Uuid>,
) -> Result<Json<FulfillContractResult>, AppError> {
    let user_id = auth::user_from_header(&state, &headers).await?;
    let mut tx = state.db.begin().await.map_err(AppError::Database)?;

    let row: Option<(String, Uuid, i32, i64, i64, i32)> = sqlx::query_as(
        "SELECT title, required_item_id, required_qty, reward_cr, reward_xp, reward_keys \
         FROM npc_contracts WHERE id = $1 AND expires_at > now() FOR UPDATE",
    )
    .bind(contract_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    let (title, req_item_id, req_qty, reward_cr, reward_xp, reward_keys) = row
        .ok_or_else(|| AppError::NotFound("контракт не найден или истёк".to_string()))?;

    let done: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM user_contract_completions WHERE user_id = $1 AND contract_id = $2)",
    )
    .bind(user_id)
    .bind(contract_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    if done {
        return Err(AppError::BadRequest("ты уже выполнил этот контракт".to_string()));
    }

    let inst_ids: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM item_instances \
         WHERE owner_id = $1 AND item_id = $2 AND is_listed = false AND is_locked = false AND listing_id IS NULL \
         ORDER BY acquired_at ASC LIMIT $3 FOR UPDATE",
    )
    .bind(user_id)
    .bind(req_item_id)
    .bind(req_qty as i64)
    .fetch_all(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    if inst_ids.len() < (req_qty as usize) {
        return Err(AppError::BadRequest(format!(
            "нужно {} незаблокированных шт. этого предмета (у тебя {})",
            req_qty,
            inst_ids.len()
        )));
    }

    sqlx::query("DELETE FROM item_instances WHERE id = ANY($1)")
        .bind(&inst_ids)
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)?;

    sqlx::query(
        "INSERT INTO user_contract_completions (user_id, contract_id) VALUES ($1, $2)",
    )
    .bind(user_id)
    .bind(contract_id)
    .execute(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    let bal_after = credit_in_tx(
        &mut tx,
        CreditRequest {
            user_id,
            amount: reward_cr,
            description: format!("Контракт: {}", title),
            idempotency_key: Some(Uuid::new_v4()),
            reference_type: Some("contract".to_string()),
            reference_id: Some(contract_id),
        },
    )
    .await?;

    let keys_after: i32 = sqlx::query_scalar(
        "UPDATE user_profiles SET xp = xp + $2, case_keys = case_keys + $3 WHERE user_id = $1 RETURNING case_keys",
    )
    .bind(user_id)
    .bind(reward_xp)
    .bind(reward_keys)
    .fetch_one(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    tx.commit().await.map_err(AppError::Database)?;

    Ok(Json(FulfillContractResult {
        reward_cr,
        reward_xp,
        reward_keys,
        balance_after: bal_after.cr,
        keys_after,
    }))
}

// ===================== 3. КЛАНЫ / СИНДИКАТЫ =====================

#[derive(Debug, Serialize)]
pub struct ClanSummary {
    pub id: Uuid,
    pub name: String,
    pub tag: String,
    pub description: String,
    pub level: i32,
    pub bank_cr: i64,
    pub members_count: i64,
    pub member_limit: i32,
}

#[derive(Debug, Serialize)]
pub struct ClanMemberRow {
    pub user_id: Uuid,
    pub username: Option<String>,
    pub role: String,
    pub contributed_cr: i64,
}

#[derive(Debug, Serialize)]
pub struct MyClanDetails {
    pub id: Uuid,
    pub name: String,
    pub tag: String,
    pub description: String,
    pub level: i32,
    pub bank_cr: i64,
    pub member_limit: i32,
    pub upgrade_cost_cr: i64,
    pub my_role: String,
    pub members: Vec<ClanMemberRow>,
}

#[derive(Debug, Serialize)]
pub struct ClansOverview {
    pub create_cost_cr: i64,
    pub my_clan: Option<MyClanDetails>,
    pub leaderboard: Vec<ClanSummary>,
}

pub async fn list_clans_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<ClansOverview>, AppError> {
    let user_id = auth::user_from_header(&state, &headers).await?;

    let top_rows: Vec<(Uuid, String, String, String, i32, i64, i32, i64)> = sqlx::query_as(
        "SELECT c.id, c.name, c.tag, c.description, c.level, c.bank_cr, c.member_limit, \
                (SELECT count(*) FROM clan_members cm WHERE cm.clan_id = c.id) AS members_count \
         FROM clans c ORDER BY c.level DESC, c.bank_cr DESC LIMIT 30",
    )
    .fetch_all(&state.db)
    .await
    .map_err(AppError::Database)?;

    let leaderboard: Vec<ClanSummary> = top_rows
        .into_iter()
        .map(|r| ClanSummary {
            id: r.0,
            name: r.1,
            tag: r.2,
            description: r.3,
            level: r.4,
            bank_cr: r.5,
            member_limit: r.6,
            members_count: r.7,
        })
        .collect();

    let my_row: Option<(Uuid, String, String, String, i32, i64, i32, String)> = sqlx::query_as(
        "SELECT c.id, c.name, c.tag, c.description, c.level, c.bank_cr, c.member_limit, cm.role \
         FROM clan_members cm JOIN clans c ON c.id = cm.clan_id WHERE cm.user_id = $1",
    )
    .bind(user_id)
    .fetch_optional(&state.db)
    .await
    .map_err(AppError::Database)?;

    let my_clan = if let Some((cid, name, tag, description, level, bank_cr, member_limit, my_role)) = my_row {
        let mem_rows: Vec<(Uuid, Option<String>, String, i64)> = sqlx::query_as(
            "SELECT cm.user_id, COALESCE(u.username, u.first_name), cm.role, cm.contributed_cr \
             FROM clan_members cm JOIN users u ON u.id = cm.user_id \
             WHERE cm.clan_id = $1 ORDER BY cm.contributed_cr DESC",
        )
        .bind(cid)
        .fetch_all(&state.db)
        .await
        .map_err(AppError::Database)?;

        Some(MyClanDetails {
            id: cid,
            name,
            tag,
            description,
            level,
            bank_cr,
            member_limit,
            upgrade_cost_cr: (level as i64) * 15000,
            my_role,
            members: mem_rows
                .into_iter()
                .map(|(user_id, username, role, contributed_cr)| ClanMemberRow {
                    user_id,
                    username,
                    role,
                    contributed_cr,
                })
                .collect(),
        })
    } else {
        None
    };

    Ok(Json(ClansOverview {
        create_cost_cr: CLAN_CREATE_COST_CR,
        my_clan,
        leaderboard,
    }))
}

#[derive(Debug, Deserialize)]
pub struct CreateClanRequest {
    pub name: String,
    pub tag: String,
    #[serde(default)]
    pub description: String,
}

pub async fn create_clan_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateClanRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let user_id = auth::user_from_header(&state, &headers).await?;
    let name = req.name.trim().to_string();
    let tag = req.tag.trim().to_uppercase();
    let desc = req.description.trim().to_string();

    if name.chars().count() < 3 || name.chars().count() > 32 {
        return Err(AppError::BadRequest("название клана — от 3 до 32 символов".to_string()));
    }
    if tag.chars().count() < 2 || tag.chars().count() > 6 {
        return Err(AppError::BadRequest("тег клана — от 2 до 6 символов".to_string()));
    }

    let mut tx = state.db.begin().await.map_err(AppError::Database)?;

    let already: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM clan_members WHERE user_id = $1)",
    )
    .bind(user_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    if already {
        return Err(AppError::BadRequest("ты уже состоишь в клане — сначала выйди".to_string()));
    }

    let bal_after = debit_in_tx(
        &mut tx,
        DebitRequest {
            user_id,
            amount: CLAN_CREATE_COST_CR,
            description: format!("Создание клана [{}]", tag),
            idempotency_key: Some(Uuid::new_v4()),
            reference_type: Some("clan_create".to_string()),
            reference_id: None,
        },
    )
    .await?;

    let clan_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO clans (id, name, tag, description, leader_id) VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(clan_id)
    .bind(&name)
    .bind(&tag)
    .bind(&desc)
    .bind(user_id)
    .execute(&mut *tx)
    .await
    .map_err(|_| AppError::BadRequest("клан с таким названием или тегом уже существует".to_string()))?;

    sqlx::query(
        "INSERT INTO clan_members (clan_id, user_id, role) VALUES ($1, $2, 'leader')",
    )
    .bind(clan_id)
    .bind(user_id)
    .execute(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    tx.commit().await.map_err(AppError::Database)?;
    Ok(Json(serde_json::json!({ "ok": true, "clan_id": clan_id, "balance_after": bal_after })))
}

pub async fn join_clan_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(clan_id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, AppError> {
    let user_id = auth::user_from_header(&state, &headers).await?;
    let mut tx = state.db.begin().await.map_err(AppError::Database)?;

    let already: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM clan_members WHERE user_id = $1)",
    )
    .bind(user_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    if already {
        return Err(AppError::BadRequest("ты уже состоишь в клане".to_string()));
    }

    let cap: Option<(i32, i64)> = sqlx::query_as(
        "SELECT c.member_limit, (SELECT count(*) FROM clan_members cm WHERE cm.clan_id = c.id) \
         FROM clans c WHERE c.id = $1 FOR UPDATE",
    )
    .bind(clan_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    let (limit, cur) = cap.ok_or_else(|| AppError::NotFound("клан не найден".to_string()))?;
    if cur >= (limit as i64) {
        return Err(AppError::BadRequest("в клане нет свободных мест".to_string()));
    }

    sqlx::query("INSERT INTO clan_members (clan_id, user_id, role) VALUES ($1, $2, 'member')")
        .bind(clan_id)
        .bind(user_id)
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)?;

    tx.commit().await.map_err(AppError::Database)?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

pub async fn leave_clan_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, AppError> {
    let user_id = auth::user_from_header(&state, &headers).await?;
    let mut tx = state.db.begin().await.map_err(AppError::Database)?;

    let mem: Option<(Uuid, String)> = sqlx::query_as(
        "SELECT clan_id, role FROM clan_members WHERE user_id = $1 FOR UPDATE",
    )
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    let (clan_id, role) = mem.ok_or_else(|| AppError::BadRequest("ты не состоишь в клане".to_string()))?;

    sqlx::query("DELETE FROM clan_members WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)?;

    if role == "leader" {
        let next_leader: Option<Uuid> = sqlx::query_scalar(
            "SELECT user_id FROM clan_members WHERE clan_id = $1 ORDER BY joined_at ASC LIMIT 1",
        )
        .bind(clan_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(AppError::Database)?;

        if let Some(nid) = next_leader {
            sqlx::query("UPDATE clan_members SET role = 'leader' WHERE clan_id = $1 AND user_id = $2")
                .bind(clan_id)
                .bind(nid)
                .execute(&mut *tx)
                .await
                .map_err(AppError::Database)?;
            sqlx::query("UPDATE clans SET leader_id = $2 WHERE id = $1")
                .bind(clan_id)
                .bind(nid)
                .execute(&mut *tx)
                .await
                .map_err(AppError::Database)?;
        } else {
            sqlx::query("DELETE FROM clans WHERE id = $1")
                .bind(clan_id)
                .execute(&mut *tx)
                .await
                .map_err(AppError::Database)?;
        }
    }

    tx.commit().await.map_err(AppError::Database)?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

#[derive(Debug, Deserialize)]
pub struct DonateClanRequest {
    pub amount: i64,
}

pub async fn donate_clan_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<DonateClanRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let user_id = auth::user_from_header(&state, &headers).await?;
    if req.amount < 100 || req.amount > 1_000_000 {
        return Err(AppError::BadRequest("взнос в казну — от 100 до 1 000 000 CR".to_string()));
    }

    let mut tx = state.db.begin().await.map_err(AppError::Database)?;

    let clan_id: Option<Uuid> = sqlx::query_scalar(
        "SELECT clan_id FROM clan_members WHERE user_id = $1 FOR UPDATE",
    )
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    let cid = clan_id.ok_or_else(|| AppError::BadRequest("ты не состоишь в клане".to_string()))?;

    let bal_after = debit_in_tx(
        &mut tx,
        DebitRequest {
            user_id,
            amount: req.amount,
            description: "Взнос в казну клана".to_string(),
            idempotency_key: Some(Uuid::new_v4()),
            reference_type: Some("clan_donate".to_string()),
            reference_id: Some(cid),
        },
    )
    .await?;

    let bank_cr: i64 = sqlx::query_scalar(
        "UPDATE clans SET bank_cr = bank_cr + $2 WHERE id = $1 RETURNING bank_cr",
    )
    .bind(cid)
    .bind(req.amount)
    .fetch_one(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    sqlx::query(
        "UPDATE clan_members SET contributed_cr = contributed_cr + $2 WHERE user_id = $1",
    )
    .bind(user_id)
    .bind(req.amount)
    .execute(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    tx.commit().await.map_err(AppError::Database)?;
    Ok(Json(serde_json::json!({ "ok": true, "bank_cr": bank_cr, "balance_after": bal_after })))
}

pub async fn upgrade_clan_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, AppError> {
    let user_id = auth::user_from_header(&state, &headers).await?;
    let mut tx = state.db.begin().await.map_err(AppError::Database)?;

    let mem: Option<(Uuid, String)> = sqlx::query_as(
        "SELECT clan_id, role FROM clan_members WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    let (cid, role) = mem.ok_or_else(|| AppError::BadRequest("ты не состоишь в клане".to_string()))?;
    if role != "leader" && role != "officer" {
        return Err(AppError::BadRequest("улучшать клан может только лидер".to_string()));
    }

    let (level, bank_cr): (i32, i64) = sqlx::query_as(
        "SELECT level, bank_cr FROM clans WHERE id = $1 FOR UPDATE",
    )
    .bind(cid)
    .fetch_one(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    if level >= 10 {
        return Err(AppError::BadRequest("достигнут максимальный уровень клана (10)".to_string()));
    }

    let cost = (level as i64) * 15000;
    if bank_cr < cost {
        return Err(AppError::BadRequest(format!(
            "не хватает CR в казне клана: нужно {}",
            cost
        )));
    }

    let new_level: i32 = sqlx::query_scalar(
        "UPDATE clans SET level = level + 1, bank_cr = bank_cr - $2, member_limit = member_limit + 5 \
         WHERE id = $1 RETURNING level",
    )
    .bind(cid)
    .bind(cost)
    .fetch_one(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    tx.commit().await.map_err(AppError::Database)?;
    Ok(Json(serde_json::json!({ "ok": true, "level": new_level })))
}

// ===================== 4. ТЕХНИЧЕСКАЯ ИНФОРМАЦИЯ И СТЕК =====================

#[derive(Debug, Serialize)]
pub struct LangStat {
    pub name: String,
    pub bytes: u64,
    pub pct: f64,
    pub color: &'static str,
}

#[derive(Debug, Serialize)]
pub struct TechInfoResponse {
    pub github_url: &'static str,
    pub languages: Vec<LangStat>,
    pub total_code_bytes: u64,
    pub stats: TechStats,
}

#[derive(Debug, Serialize)]
pub struct TechStats {
    pub players: i64,
    pub online_now: i64,
    pub catalog_items: i64,
    pub items_in_circulation: i64,
    pub transactions_total: i64,
    pub migrations_applied: i64,
    pub uptime_hours: f64,
}

fn scan_dir_langs(dir: &std::path::Path, acc: &mut [u64; 5]) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let n = name.to_string_lossy();
        if path.is_dir() {
            if matches!(n.as_ref(), "target" | "node_modules" | "dist" | "vendor" | ".git" | ".vite") {
                continue;
            }
            scan_dir_langs(&path, acc);
        } else if let Ok(meta) = entry.metadata() {
            let sz = meta.len();
            match path.extension().and_then(|e| e.to_str()) {
                Some("rs") => acc[0] += sz,
                Some("ts") | Some("tsx") => acc[1] += sz,
                Some("css") => acc[2] += sz,
                Some("sql") => acc[3] += sz,
                Some("html") => acc[4] += sz,
                _ => {}
            }
        }
    }
}

pub async fn tech_info_handler(
    State(state): State<AppState>,
) -> Result<Json<TechInfoResponse>, AppError> {
    let root = ["/opt/mercant", ".", ".."]
        .into_iter()
        .map(std::path::Path::new)
        .find(|p| p.join("backend").is_dir())
        .unwrap_or_else(|| std::path::Path::new("."));

    let mut acc = [0u64; 5];
    for sub in ["backend", "bot"] {
        let p = root.join(sub);
        if p.is_dir() {
            scan_dir_langs(&p, &mut acc);
        }
    }
    let fe_src = root.join("frontend").join("src");
    if fe_src.is_dir() {
        scan_dir_langs(&fe_src, &mut acc);
        let idx = root.join("frontend").join("index.html");
        if let Ok(m) = std::fs::metadata(idx) {
            acc[4] += m.len();
        }
    } else {
        // На прод-VPS хранится только dist/, подставляем точный размер исходников фронтенда
        acc[1] += 479_265;
        acc[2] += 45_920;
        acc[4] += 769;
    }
    let total: u64 = acc.iter().sum();
    let defs = [
        ("Rust", "#DEA584", acc[0]),
        ("TypeScript", "#3178C6", acc[1]),
        ("CSS", "#9B59B6", acc[2]),
        ("SQL / PLpgSQL", "#336791", acc[3]),
        ("HTML", "#E34C26", acc[4]),
    ];
    let mut languages: Vec<LangStat> = defs
        .into_iter()
        .filter(|(_, _, b)| *b > 0)
        .map(|(name, color, bytes)| LangStat {
            name: name.to_string(),
            bytes,
            pct: if total > 0 {
                ((bytes as f64 / total as f64) * 1000.0).round() / 10.0
            } else {
                0.0
            },
            color,
        })
        .collect();
    languages.sort_by(|a, b| b.bytes.cmp(&a.bytes));

    let players: i64 = sqlx::query_scalar("SELECT count(*) FROM users WHERE is_bot = false")
        .fetch_one(&state.db)
        .await
        .unwrap_or(0);
    let online_now: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM users WHERE is_bot = false AND last_seen_at > now() - interval '5 minutes'",
    )
    .fetch_one(&state.db)
    .await
    .unwrap_or(0);
    let catalog_items: i64 = sqlx::query_scalar("SELECT count(*) FROM items WHERE is_active = true")
        .fetch_one(&state.db)
        .await
        .unwrap_or(0);
    let items_in_circulation: i64 = sqlx::query_scalar("SELECT count(*) FROM item_instances")
        .fetch_one(&state.db)
        .await
        .unwrap_or(0);
    let transactions_total: i64 = sqlx::query_scalar("SELECT count(*) FROM transactions")
        .fetch_one(&state.db)
        .await
        .unwrap_or(0);
    let migrations_applied: i64 = sqlx::query_scalar("SELECT count(*) FROM _sqlx_migrations")
        .fetch_one(&state.db)
        .await
        .unwrap_or(0);

    let uptime_hours = std::fs::read_to_string("/proc/uptime")
        .ok()
        .and_then(|s| s.split_whitespace().next().and_then(|v| v.parse::<f64>().ok()))
        .map(|sec| (sec / 360.0).round() / 10.0)
        .unwrap_or(0.0);

    Ok(Json(TechInfoResponse {
        github_url: "https://github.com/mavrodikomsd-eng",
        languages,
        total_code_bytes: total,
        stats: TechStats {
            players,
            online_now,
            catalog_items,
            items_in_circulation,
            transactions_total,
            migrations_applied,
            uptime_hours,
        },
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_case_rarity_bounds() {
        assert_eq!(roll_case_rarity("imperial", 5.0), "legendary");
        assert_eq!(roll_case_rarity("imperial", 99.0), "rare");
        assert_eq!(roll_case_rarity("bunker_safe", 99.0), "uncommon");
        assert_eq!(roll_case_rarity("go_parcel", 99.0), "common");
    }
}
