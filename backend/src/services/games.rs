//! Аркадные мини-игры MERCANT: Меркант Джамп (Doodle Jump), Башня Мерканта (Stack) и Ловец сокровищ.
//! Валидация забега на сервере по времени + дневной лимит заработка CR против накрутки.

use crate::auth;
use crate::errors::AppError;
use crate::services::balances::{credit_in_tx, CreditRequest};
use crate::AppState;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::Json;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

pub const DAILY_MINIGAME_CR_CAP: i64 = 1500;
const RUN_COOLDOWN_SECS: i64 = 3;

#[derive(Debug, Serialize, FromRow)]
pub struct MinigameRecordRow {
    pub game: String,
    pub best_score: i32,
}

#[derive(Debug, Serialize, FromRow)]
pub struct MinigameLeaderRow {
    pub game: String,
    pub username: String,
    pub best_score: i32,
}

#[derive(Debug, Serialize)]
pub struct GamesSummary {
    pub daily_earned_cr: i64,
    pub daily_cap_cr: i64,
    pub best_scores: Vec<MinigameRecordRow>,
    pub leaderboard: Vec<MinigameLeaderRow>,
}

fn validate_game(game: &str) -> Result<&'static str, AppError> {
    match game {
        "jump" => Ok("jump"),
        "tower" => Ok("tower"),
        "catcher" => Ok("catcher"),
        _ => Err(AppError::BadRequest("неизвестная мини-игра".to_string())),
    }
}

pub fn compute_minigame_reward(game: &str, score: i32, elapsed_secs: i64) -> (i32, i64) {
    let secs = elapsed_secs.max(1);
    let safe_score = score.max(0);
    let (clamped, raw_cr) = match game {
        "jump" => {
            let max_possible = (secs.saturating_mul(150).saturating_add(120)).min(100_000) as i32;
            let s = safe_score.min(max_possible);
            let cr = ((s as i64) / 15).min(240);
            (s, cr)
        }
        "tower" => {
            let max_possible = (secs.saturating_mul(3).saturating_add(6)).min(500) as i32;
            let s = safe_score.min(max_possible);
            let cr = ((s as i64) * 6).min(220);
            (s, cr)
        }
        "catcher" => {
            let max_possible = (secs.saturating_mul(25).saturating_add(40)).min(10_000) as i32;
            let s = safe_score.min(max_possible);
            let cr = ((s as i64) / 3).min(200);
            (s, cr)
        }
        _ => (0, 0),
    };
    (clamped, raw_cr.max(0))
}

async fn daily_earned(state: &AppState, user_id: Uuid) -> Result<i64, AppError> {
    sqlx::query_scalar(
        "SELECT COALESCE(SUM(reward_cr), 0)::BIGINT FROM minigame_runs \
         WHERE user_id = $1 AND status = 'finished' AND finished_at >= date_trunc('day', now())",
    )
    .bind(user_id)
    .fetch_one(&state.db)
    .await
    .map_err(AppError::Database)
}

/// GET /games/summary — дневной прогресс награды, личные рекорды и топ по играм.
pub async fn summary_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<GamesSummary>, AppError> {
    let user_id = auth::user_from_header(&state, &headers).await?;
    let daily_earned_cr = daily_earned(&state, user_id).await?;

    let best_scores = sqlx::query_as::<_, MinigameRecordRow>(
        "SELECT game, COALESCE(MAX(score), 0)::INT AS best_score \
         FROM minigame_runs WHERE user_id = $1 AND status = 'finished' GROUP BY game",
    )
    .bind(user_id)
    .fetch_all(&state.db)
    .await
    .map_err(AppError::Database)?;

    let leaderboard = sqlx::query_as::<_, MinigameLeaderRow>(
        "SELECT DISTINCT ON (mr.game, mr.user_id) mr.game, COALESCE(u.username, u.first_name, 'Игрок') AS username, \
                MAX(mr.score)::INT AS best_score \
         FROM minigame_runs mr JOIN users u ON u.id = mr.user_id \
         WHERE mr.status = 'finished' AND mr.score > 0 \
         GROUP BY mr.game, mr.user_id, u.username, u.first_name \
         ORDER BY mr.game, best_score DESC",
    )
    .fetch_all(&state.db)
    .await
    .map_err(AppError::Database)?;

    Ok(Json(GamesSummary {
        daily_earned_cr,
        daily_cap_cr: DAILY_MINIGAME_CR_CAP,
        best_scores,
        leaderboard,
    }))
}

#[derive(Debug, Deserialize)]
pub struct StartGameRequest {
    pub game: String,
}

#[derive(Debug, Serialize)]
pub struct StartGameResponse {
    pub run_id: Uuid,
    pub daily_earned_cr: i64,
    pub daily_cap_cr: i64,
}

/// POST /games/start — фиксирует серверное время начала забега.
pub async fn start_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<StartGameRequest>,
) -> Result<Json<StartGameResponse>, AppError> {
    let user_id = auth::user_from_header(&state, &headers).await?;
    let game = validate_game(&req.game)?;

    let recent: Option<(i32,)> = sqlx::query_as(
        "SELECT 1 FROM minigame_runs WHERE user_id = $1 AND started_at > now() - ($2 * interval '1 second') LIMIT 1",
    )
    .bind(user_id)
    .bind(RUN_COOLDOWN_SECS as i32)
    .fetch_optional(&state.db)
    .await
    .map_err(AppError::Database)?;
    if recent.is_some() {
        return Err(AppError::BadRequest(
            "слишком быстро — подожди пару секунд".to_string(),
        ));
    }

    // Закрываем старые незавершённые забеги этого игрока
    sqlx::query(
        "UPDATE minigame_runs SET status = 'abandoned', finished_at = now() WHERE user_id = $1 AND status = 'playing'",
    )
    .bind(user_id)
    .execute(&state.db)
    .await
    .map_err(AppError::Database)?;

    let run_id = Uuid::new_v4();
    sqlx::query("INSERT INTO minigame_runs (id, user_id, game) VALUES ($1, $2, $3)")
        .bind(run_id)
        .bind(user_id)
        .bind(game)
        .execute(&state.db)
        .await
        .map_err(AppError::Database)?;

    let earned = daily_earned(&state, user_id).await?;
    Ok(Json(StartGameResponse {
        run_id,
        daily_earned_cr: earned,
        daily_cap_cr: DAILY_MINIGAME_CR_CAP,
    }))
}

#[derive(Debug, Deserialize)]
pub struct FinishGameRequest {
    pub run_id: Uuid,
    pub score: i32,
}

#[derive(Debug, Serialize)]
pub struct FinishGameResponse {
    pub score: i32,
    pub reward_cr: i64,
    pub daily_earned_cr: i64,
    pub daily_cap_cr: i64,
    pub best_score: i32,
    pub balance_after: i64,
}

/// POST /games/finish — проверяет длительность, начисляет CR в пределах дневного лимита.
pub async fn finish_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<FinishGameRequest>,
) -> Result<Json<FinishGameResponse>, AppError> {
    let user_id = auth::user_from_header(&state, &headers).await?;
    let mut tx = state.db.begin().await.map_err(AppError::Database)?;

    let row: Option<(String, String, DateTime<Utc>)> = sqlx::query_as(
        "SELECT game, status, started_at FROM minigame_runs WHERE id = $1 AND user_id = $2 FOR UPDATE",
    )
    .bind(req.run_id)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    let (game, status, started_at) =
        row.ok_or_else(|| AppError::NotFound("забег не найден".to_string()))?;
    if status != "playing" {
        return Err(AppError::BadRequest("результат этого забега уже сохранён".to_string()));
    }

    let elapsed = (Utc::now() - started_at).num_seconds().max(1);
    let (clamped_score, raw_reward) = compute_minigame_reward(&game, req.score, elapsed);

    let already_today: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(reward_cr), 0)::BIGINT FROM minigame_runs \
         WHERE user_id = $1 AND status = 'finished' AND finished_at >= date_trunc('day', now())",
    )
    .bind(user_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    let remaining_cap = (DAILY_MINIGAME_CR_CAP - already_today).max(0);
    let reward_cr = raw_reward.min(remaining_cap);

    sqlx::query(
        "UPDATE minigame_runs SET status = 'finished', score = $1, reward_cr = $2, finished_at = now() WHERE id = $3",
    )
    .bind(clamped_score)
    .bind(reward_cr)
    .bind(req.run_id)
    .execute(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    let balance_after = if reward_cr > 0 {
        let game_title = match game.as_str() {
            "jump" => "Меркант Джамп",
            "tower" => "Башня Мерканта",
            _ => "Ловец артефактов",
        };
        credit_in_tx(
            &mut tx,
            CreditRequest {
                user_id,
                amount: reward_cr,
                description: format!("Мини-игра «{}» (счёт: {})", game_title, clamped_score),
                idempotency_key: Some(req.run_id),
                reference_type: Some("minigame".to_string()),
                reference_id: Some(req.run_id),
            },
        )
        .await?
        .cr
    } else {
        sqlx::query_scalar("SELECT cr FROM balances WHERE user_id = $1")
            .bind(user_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(AppError::Database)?
    };

    let best_score: i32 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(score), 0)::INT FROM minigame_runs WHERE user_id = $1 AND game = $2 AND status = 'finished'",
    )
    .bind(user_id)
    .bind(&game)
    .fetch_one(&mut *tx)
    .await
    .map_err(AppError::Database)?;

    tx.commit().await.map_err(AppError::Database)?;

    Ok(Json(FinishGameResponse {
        score: clamped_score,
        reward_cr,
        daily_earned_cr: already_today + reward_cr,
        daily_cap_cr: DAILY_MINIGAME_CR_CAP,
        best_score,
        balance_after,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_minigame_reward_clamps_cheated_score() {
        // Если прислали 999999 очков за 2 секунды игры — сервер обрежет счёт и награду
        let (clamped, cr) = compute_minigame_reward("jump", 999_999, 2);
        assert!(clamped <= 420);
        assert!(cr <= 240);
    }
}
