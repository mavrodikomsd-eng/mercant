//! Витрина профиля и публичная страница игрока.
//! Витрина — предмет, которым игрок хвастается; страница игрока видна из топа.

use crate::auth;
use crate::errors::AppError;
use crate::AppState;
use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::Json;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// XP, необходимый для каждого уровня (уровень = 1 + xp / XP_PER_LEVEL).
pub const XP_PER_LEVEL: i64 = 1000;

/// Предмет на витрине.
#[derive(Debug, Serialize)]
pub struct ShowcaseItem {
    pub name: String,
    pub rarity: String,
}

/// Предмет в публичном инвентаре игрока (для просмотра профиля и предложения обмена).
#[derive(Debug, Serialize)]
pub struct PlayerInventoryItem {
    pub id: Uuid,
    pub name: String,
    pub rarity: String,
    pub condition: String,
}

/// Публичный профиль игрока.
#[derive(Debug, Serialize)]
pub struct PlayerProfile {
    pub user_id: Uuid,
    pub is_premium: bool,
    pub username: String,
    pub level: i32,
    pub xp: i64,
    pub xp_to_next: i64,
    pub rep: i64,
    pub cr: i64,
    pub hours_in_game: f64,
    pub member_since: String,
    pub showcase: Option<ShowcaseItem>,
    pub showcase_items: Vec<ShowcaseItem>,
    pub inventory: Vec<PlayerInventoryItem>,
}

/// Строка поиска игроков.
#[derive(Debug, Serialize)]
pub struct PlayerSearchEntry {
    pub user_id: Uuid,
    pub username: Option<String>,
    pub first_name: Option<String>,
    pub level: i32,
    pub cr: i64,
    pub is_premium: bool,
}

#[derive(Debug, Deserialize)]
pub struct SearchPlayersQuery {
    #[serde(default)]
    pub q: String,
}

/// GET /players?q=... — поиск игроков по нику/имени (или список игроков).
pub async fn search_players_handler(
    State(state): State<AppState>,
    Query(query): Query<SearchPlayersQuery>,
) -> Result<Json<Vec<PlayerSearchEntry>>, AppError> {
    let q = query.q.trim().trim_start_matches('@').to_string();
    let rows: Vec<(Uuid, Option<String>, Option<String>, i64, i64, bool)> = if q.is_empty() {
        sqlx::query_as(
            "SELECT u.id, u.username, u.first_name, COALESCE(p.xp, 0), COALESCE(b.cr, 0), \
                    (p.premium_until IS NOT NULL AND p.premium_until > now()) AS is_premium \
             FROM users u \
             LEFT JOIN user_profiles p ON p.user_id = u.id \
             LEFT JOIN balances b ON b.user_id = u.id \
             WHERE u.is_banned = false AND u.is_bot = false AND u.username IS NOT NULL \
             ORDER BY b.cr DESC NULLS LAST LIMIT 20",
        )
        .fetch_all(&state.db)
        .await
        .map_err(AppError::Database)?
    } else if let Ok(tg_num) = q.parse::<i64>() {
        sqlx::query_as(
            "SELECT u.id, u.username, u.first_name, COALESCE(p.xp, 0), COALESCE(b.cr, 0), \
                    (p.premium_until IS NOT NULL AND p.premium_until > now()) AS is_premium \
             FROM users u \
             LEFT JOIN user_profiles p ON p.user_id = u.id \
             LEFT JOIN balances b ON b.user_id = u.id \
             WHERE u.is_banned = false AND u.is_bot = false AND u.telegram_id = $1 \
             LIMIT 20",
        )
        .bind(tg_num)
        .fetch_all(&state.db)
        .await
        .map_err(AppError::Database)?
    } else {
        let pattern = format!("%{}%", q);
        sqlx::query_as(
            "SELECT u.id, u.username, u.first_name, COALESCE(p.xp, 0), COALESCE(b.cr, 0), \
                    (p.premium_until IS NOT NULL AND p.premium_until > now()) AS is_premium \
             FROM users u \
             LEFT JOIN user_profiles p ON p.user_id = u.id \
             LEFT JOIN balances b ON b.user_id = u.id \
             WHERE u.is_banned = false AND u.is_bot = false AND (u.username ILIKE $1 OR u.first_name ILIKE $1) \
             ORDER BY b.cr DESC NULLS LAST LIMIT 20",
        )
        .bind(pattern)
        .fetch_all(&state.db)
        .await
        .map_err(AppError::Database)?
    };

    Ok(Json(
        rows.into_iter()
            .map(|(user_id, username, first_name, xp, cr, is_premium)| PlayerSearchEntry {
                user_id,
                username,
                first_name,
                level: (1 + xp / XP_PER_LEVEL) as i32,
                cr,
                is_premium,
            })
            .collect(),
    ))
}

/// Запрос на установку витрины (до 3 предметов: action = add | remove | set).
#[derive(Debug, serde::Deserialize)]
pub struct ShowcaseSetRequest {
    pub instance_id: Option<String>,
    #[serde(default)]
    pub action: Option<String>,
}

async fn load_showcase_items(state: &AppState, user_id: Uuid) -> Result<Vec<ShowcaseItem>, AppError> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT i.name, i.rarity \
         FROM user_profiles p \
         CROSS JOIN LATERAL unnest(p.showcase_ids) WITH ORDINALITY AS u(inst_id, ord) \
         JOIN item_instances ii ON ii.id = u.inst_id AND ii.owner_id = p.user_id \
         JOIN items i ON i.id = ii.item_id \
         WHERE p.user_id = $1 \
         ORDER BY u.ord",
    )
    .bind(user_id)
    .fetch_all(&state.db)
    .await
    .map_err(AppError::Database)?;

    Ok(rows
        .into_iter()
        .map(|(name, rarity)| ShowcaseItem { name, rarity })
        .collect())
}

/// POST /profile/showcase — поставить/добавить/убрать предмет на витрину (до 3 слотов).
pub async fn showcase_set_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<ShowcaseSetRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let user_id = auth::user_from_header(&state, &headers).await?;
    let action = req.action.as_deref().unwrap_or("set");

    let mut current: Vec<Uuid> = sqlx::query_scalar(
        "SELECT COALESCE(showcase_ids, '{}'::uuid[]) FROM user_profiles WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_optional(&state.db)
    .await
    .map_err(AppError::Database)?
    .unwrap_or_default();

    match (&req.instance_id, action) {
        (None, _) => {
            current.clear();
        }
        (Some(id), "remove") => {
            let instance_id = Uuid::parse_str(id)
                .map_err(|_| AppError::BadRequest("неверный id предмета".to_string()))?;
            current.retain(|x| *x != instance_id);
        }
        (Some(id), act) => {
            let instance_id = Uuid::parse_str(id)
                .map_err(|_| AppError::BadRequest("неверный id предмета".to_string()))?;
            let owned: Option<(Uuid,)> =
                sqlx::query_as("SELECT id FROM item_instances WHERE id = $1 AND owner_id = $2")
                    .bind(instance_id)
                    .bind(user_id)
                    .fetch_optional(&state.db)
                    .await
                    .map_err(AppError::Database)?;
            if owned.is_none() {
                return Err(AppError::BadRequest(
                    "этот предмет тебе не принадлежит".to_string(),
                ));
            }
            if act == "add" {
                current.retain(|x| *x != instance_id);
                if current.len() >= 3 {
                    return Err(AppError::BadRequest(
                        "на витрине максимум 3 предмета — сначала убери один".to_string(),
                    ));
                }
                current.push(instance_id);
            } else {
                current = vec![instance_id];
            }
        }
    }

    let first = current.first().copied();
    sqlx::query("UPDATE user_profiles SET showcase_ids = $2, showcase_instance_id = $3 WHERE user_id = $1")
        .bind(user_id)
        .bind(&current)
        .bind(first)
        .execute(&state.db)
        .await
        .map_err(AppError::Database)?;

    Ok(Json(serde_json::json!({ "ok": true, "showcase_ids": current })))
}

/// GET /players/:username — публичный профиль игрока (виден из топа и поиска).
pub async fn player_profile_handler(
    State(state): State<AppState>,
    Path(username): Path<String>,
) -> Result<Json<PlayerProfile>, AppError> {
    let key = username.trim().trim_start_matches('@').to_string();
    let row: Option<(
        Uuid,
        bool,
        String,
        i64,
        i64,
        i64,
        i64,
        chrono::DateTime<chrono::Utc>,
        Option<String>,
        Option<String>,
    )> = sqlx::query_as(
        "SELECT u.id, \
                (p.premium_until IS NOT NULL AND p.premium_until > now()) AS is_premium, \
                COALESCE(u.username, u.first_name, 'Игрок'), b.cr, p.xp, p.rep, \
                COALESCE(u.total_seconds, 0), u.created_at, \
                i.name, i.rarity \
         FROM users u \
         JOIN balances b ON b.user_id = u.id \
         JOIN user_profiles p ON p.user_id = u.id \
         LEFT JOIN item_instances ii ON ii.id = p.showcase_instance_id \
         LEFT JOIN items i ON i.id = ii.item_id \
         WHERE LOWER(u.username) = LOWER($1) OR u.id::text = $1",
    )
    .bind(&key)
    .fetch_optional(&state.db)
    .await
    .map_err(AppError::Database)?;

    let (user_id, is_premium, name, cr, xp, rep, total_seconds, created_at, s_name, s_rarity) = match row {
        Some(r) => r,
        None => {
            return Err(AppError::NotFound(format!(
                "игрок {} не найден",
                username
            )))
        }
    };

    let inv_rows: Vec<(Uuid, String, String, String)> = sqlx::query_as(
        "SELECT ii.id, i.name, i.rarity, ii.condition \
         FROM item_instances ii \
         JOIN items i ON i.id = ii.item_id \
         WHERE ii.owner_id = $1 AND ii.is_listed = false AND ii.listing_id IS NULL \
         ORDER BY ii.acquired_at DESC LIMIT 50",
    )
    .bind(user_id)
    .fetch_all(&state.db)
    .await
    .map_err(AppError::Database)?;

    let inventory = inv_rows
        .into_iter()
        .map(|(id, name, rarity, condition)| PlayerInventoryItem {
            id,
            name,
            rarity,
            condition,
        })
        .collect();

    let showcase_items = load_showcase_items(&state, user_id).await?;
    let first_showcase = showcase_items.first().map(|s| ShowcaseItem {
        name: s.name.clone(),
        rarity: s.rarity.clone(),
    }).or_else(|| match (s_name, s_rarity) {
        (Some(n), Some(r)) => Some(ShowcaseItem { name: n, rarity: r }),
        _ => None,
    });

    Ok(Json(PlayerProfile {
        user_id,
        is_premium,
        username: name,
        level: (1 + xp / XP_PER_LEVEL) as i32,
        xp: xp % XP_PER_LEVEL,
        xp_to_next: XP_PER_LEVEL,
        rep,
        cr,
        hours_in_game: total_seconds as f64 / 3600.0,
        member_since: created_at.to_rfc3339(),
        showcase: first_showcase,
        showcase_items,
        inventory,
    }))
}

/// Ответ GET /profile/showcase.
#[derive(Debug, Serialize)]
pub struct OwnShowcase {
    pub showcase: Option<ShowcaseItem>,
    pub showcase_items: Vec<ShowcaseItem>,
}

/// GET /profile/showcase — своя витрина (личность из X-Init-Data).
pub async fn showcase_get_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<OwnShowcase>, AppError> {
    let user_id = auth::user_from_header(&state, &headers).await?;
    let showcase_items = load_showcase_items(&state, user_id).await?;
    let showcase = showcase_items.first().map(|s| ShowcaseItem {
        name: s.name.clone(),
        rarity: s.rarity.clone(),
    });

    Ok(Json(OwnShowcase {
        showcase,
        showcase_items,
    }))
}
