//! Per-engine route mounting.
//!
//! Every engine is exposed as its own Battlesnake under `/<engine-name>`:
//!
//! ```text
//! GET  /<name>               snake info / appearance
//! POST /<name>/start|move|end
//! GET  /<name>/config        current engine params        (API key)
//! POST /<name>/config        update engine params         (API key)
//! POST /<name>/config/reset  reset engine params          (API key)
//! GET  /<name>/config/history params sets the engine has run (API key)
//! ```
//!
//! Handlers are generic over [`SnakeEngine`], so each engine gets statically
//! dispatched routes with its engine instance stored in scope-local app data.
//! Game bookkeeping (active-game tracking, training and stats logging) is
//! shared here so engines only implement move logic.

use actix_web::dev::Service;
use actix_web::web::{self, Data, Json, get, post};
use actix_web::{HttpRequest, HttpResponse};
use fusion_core::SnakeEngine;
use futures_util::future::Either;
use log::{error, info};
use serde::Serialize;
use sqlx::SqlitePool;

use crate::arena::ArenaQueue;
use crate::auth;
use crate::db;
use crate::logged_json::LoggedJson;
use crate::logic;
use crate::responses::{ErrorResponse, InfoResponse, MoveResponse, ParamsHistoryResponse};
use crate::stats::{self, ActiveGames, cleanup_stale_games};
use crate::training::TrainingLogger;
use fusion_models::{GameSource, GameState, GameType};

/// Mount the Battlesnake and config routes for `engine` under `/<engine.name()>`.
pub fn configure_engine<E>(cfg: &mut web::ServiceConfig, engine: E)
where
    E: SnakeEngine + Clone + Send + Sync + 'static,
{
    let name = engine.name();
    cfg.service(
        web::scope(&format!("/{name}"))
            .app_data(Data::new(engine))
            .route("", get().to(handle_info::<E>))
            .route("/", get().to(handle_info::<E>))
            .route("/start", post().to(handle_start::<E>))
            .route("/move", post().to(handle_move::<E>))
            .route("/end", post().to(handle_end::<E>))
            .service(
                web::scope("/config")
                    .wrap_fn(|req, service| {
                        if let Err(error) = auth::validate_api_key(req.request()) {
                            Either::Left(async move { Err(error) })
                        } else {
                            Either::Right(service.call(req))
                        }
                    })
                    .route("", get().to(handle_get_config::<E>))
                    .route("", post().to(handle_set_config::<E>))
                    .route("/reset", post().to(handle_reset_config::<E>))
                    .route("/history", get().to(handle_config_history::<E>)),
            ),
    );
}

// ---------------------------------------------------------------------------
// Battlesnake API
// ---------------------------------------------------------------------------

#[utoipa::path(
    get,
    path = "/{engine}",
    tag = "Battlesnake API",
    params(("engine" = String, Path, description = "Engine name, e.g. `standard`")),
    responses(
        (status = 200, description = "Snake metadata and appearance", body = InfoResponse)
    )
)]
pub async fn handle_info<E: SnakeEngine + 'static>(engine: Data<E>) -> HttpResponse {
    let appearance = engine.info();
    info!("INFO {}", engine.name());
    HttpResponse::Ok().json(InfoResponse {
        apiversion: "1",
        author: "fusionstreak",
        color: appearance.color,
        head: appearance.head,
        tail: appearance.tail,
        version: env!("CARGO_PKG_VERSION"),
    })
}

#[utoipa::path(
    post,
    path = "/{engine}/start",
    tag = "Battlesnake API",
    params(("engine" = String, Path, description = "Engine name, e.g. `standard`")),
    request_body = GameState,
    responses(
        (status = 200, description = "Game acknowledged")
    )
)]
pub async fn handle_start<E: SnakeEngine + 'static>(
    req: HttpRequest,
    engine: Data<E>,
    game_state: LoggedJson<GameState>,
    active_games: Data<ActiveGames>,
) -> HttpResponse {
    let name = engine.name();
    logic::start(name, &game_state.game);

    let source = request_source(&req);
    let game_type = GameType::from_game(&game_state.game);

    let start_hash = params_hash(&engine.get_params().await);

    if let Ok(mut games) = active_games.lock() {
        games.insert(
            (name, game_state.game.id.clone()),
            stats::ActiveGame {
                last_turn: 0,
                started_at: time::OffsetDateTime::now_utc(),
                starting_length: game_state.you.length,
                max_length_reached: game_state.you.length,
                source,
                game_type,
                player_count: u32::try_from(game_state.board.snakes.len()).unwrap_or(u32::MAX),
                params_hash: start_hash,
            },
        );

        // Cleanup stale games (older than 6 hours)
        drop(games); // Release the lock before cleanup
        cleanup_stale_games(&active_games, 6 * 60 * 60);
    }

    HttpResponse::Ok().finish()
}

#[utoipa::path(
    post,
    path = "/{engine}/move",
    tag = "Battlesnake API",
    params(("engine" = String, Path, description = "Engine name, e.g. `standard`")),
    request_body = GameState,
    responses(
        (status = 200, description = "Chosen move direction", body = MoveResponse)
    )
)]
pub async fn handle_move<E: SnakeEngine + 'static>(
    engine: Data<E>,
    game_state: LoggedJson<GameState>,
    active_games: Data<ActiveGames>,
    training: Data<TrainingLogger>,
) -> HttpResponse {
    let decision = engine
        .get_move(
            &game_state.game,
            game_state.turn,
            &game_state.board,
            &game_state.you,
        )
        .await;

    let key = (engine.name(), game_state.game.id.clone());

    // Fire-and-forget: insert turn features into SQLite in the background
    training.log_turn(key.0, key.1.clone(), decision.features);

    if let Ok(mut games) = active_games.lock()
        && let Some(game) = games.get_mut(&key)
    {
        game.last_turn = game_state.turn.cast_unsigned();
        game.max_length_reached = game.max_length_reached.max(game_state.you.length);
    }

    HttpResponse::Ok().json(MoveResponse {
        chosen_move: decision.chosen_move,
    })
}

/// Stable FNV-1a hash of an engine's serialized params, used to attribute
/// game results to the params that played them.
pub(crate) fn params_hash<P: Serialize>(params: &P) -> Option<u64> {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    let bytes = serde_json::to_vec(params).ok()?;
    Some(bytes.iter().fold(OFFSET, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(PRIME)
    }))
}

/// Where a request came from, by its `User-Agent`.
fn request_source(req: &HttpRequest) -> GameSource {
    GameSource::from_user_agent(
        req.headers()
            .get(actix_web::http::header::USER_AGENT)
            .and_then(|v| v.to_str().ok()),
    )
}

#[utoipa::path(
    post,
    path = "/{engine}/end",
    tag = "Battlesnake API",
    params(("engine" = String, Path, description = "Engine name, e.g. `standard`")),
    request_body = GameState,
    responses(
        (status = 200, description = "Game ended")
    )
)]
pub async fn handle_end<E: SnakeEngine + 'static>(
    req: HttpRequest,
    engine: Data<E>,
    game_state: LoggedJson<GameState>,
    active_games: Data<ActiveGames>,
    training: Data<TrainingLogger>,
    arena: Data<Option<ArenaQueue>>,
) -> HttpResponse {
    let name = engine.name();
    let (won, is_draw) = logic::end(
        name,
        &game_state.game,
        game_state.turn,
        &game_state.board,
        &game_state.you,
    );

    let tracked = if let Ok(mut games) = active_games.lock() {
        let tracked = games.remove(&(name, game_state.game.id.clone()));
        if tracked.is_none() {
            log::warn!(
                "Game {} (engine={name}) not found in active games",
                game_state.game.id
            );
        }
        tracked
    } else {
        log::error!("Failed to acquire active games lock");
        None
    };

    let params_hash =
        stats::outcome_params_hash(tracked.as_ref(), params_hash(&engine.get_params().await));
    // The `/end` board no longer holds eliminated snakes, so only a tracked
    // game knows the starting count; `insert_outcome` falls back to the turns log.
    let player_count = tracked.as_ref().map(|g| g.player_count);

    let (turns, food_eaten, source, game_type, max_length_reached) = match tracked {
        Some(game) => (
            game.last_turn,
            game_state.you.length.saturating_sub(game.starting_length),
            game.source,
            game.game_type,
            game.max_length_reached,
        ),
        // Not tracked (e.g. started before a restart): the request itself still says who sent it.
        None => (
            game_state.turn.cast_unsigned(),
            0,
            request_source(&req),
            GameType::from_game(&game_state.game),
            game_state.you.length,
        ),
    };

    // Fire-and-forget: write outcome + aggregate stats to SQLite
    training.log_outcome(
        name,
        game_state.game.id.clone(),
        db::OutcomeRecord::new(
            won,
            is_draw,
            turns,
            food_eaten,
            source,
            game_type,
            max_length_reached,
        )
        .attributed_to(params_hash, env!("CARGO_PKG_VERSION"))
        .with_player_count(player_count)
        .with_you_id(game_state.you.id.clone()),
    );
    training.log_game_stats(name, turns, food_eaten, won, is_draw);

    // Queues a background fetch; no Arena I/O happens on this request.
    if source == GameSource::OfficialArena
        && let Some(queue) = arena.as_ref()
    {
        queue.nudge(name, &game_state.game.id);
    }

    HttpResponse::Ok().finish()
}

// ---------------------------------------------------------------------------
// Engine params config
// ---------------------------------------------------------------------------

#[utoipa::path(
    get,
    path = "/{engine}/config",
    tag = "Config",
    params(("engine" = String, Path, description = "Engine name, e.g. `standard`")),
    security(("api_key" = [])),
    responses(
        (status = 200, description = "Current engine parameters (schema per engine, e.g. `HeuristicParams` for `standard`)", body = Object),
        (status = 401, description = "Unauthorized")
    )
)]
pub async fn handle_get_config<E: SnakeEngine + 'static>(engine: Data<E>) -> HttpResponse {
    HttpResponse::Ok().json(engine.get_params().await)
}

#[utoipa::path(
    post,
    path = "/{engine}/config",
    tag = "Config",
    params(("engine" = String, Path, description = "Engine name, e.g. `standard`")),
    request_body(content = Object, description = "Engine parameters (schema per engine, e.g. `HeuristicParams` for `standard`)"),
    security(("api_key" = [])),
    responses(
        (status = 200, description = "Parameters updated"),
        (status = 400, description = "Validation error", body = ErrorResponse),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Disk write failure", body = ErrorResponse)
    )
)]
pub async fn handle_set_config<E: SnakeEngine + 'static>(
    engine: Data<E>,
    body: Json<E::Params>,
    training: Data<TrainingLogger>,
) -> HttpResponse {
    let name = engine.name();
    if let Err(e) = engine.set_params(body.into_inner()).await {
        let status = if e.starts_with("Validation failed:") {
            actix_web::http::StatusCode::BAD_REQUEST
        } else {
            error!("Failed to persist {name} engine params to disk: {e}");
            actix_web::http::StatusCode::INTERNAL_SERVER_ERROR
        };
        return HttpResponse::build(status).json(ErrorResponse { error: e });
    }

    log_current_params(engine.get_ref(), &training).await;
    info!("{name} engine params updated via POST /{name}/config");
    HttpResponse::Ok().json(serde_json::json!({"status": "ok", "message": "Parameters updated"}))
}

#[utoipa::path(
    post,
    path = "/{engine}/config/reset",
    tag = "Config",
    params(("engine" = String, Path, description = "Engine name, e.g. `standard`")),
    security(("api_key" = [])),
    responses(
        (status = 200, description = "Parameters reset to defaults"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Disk write failure", body = ErrorResponse)
    )
)]
pub async fn handle_reset_config<E: SnakeEngine + 'static>(
    engine: Data<E>,
    training: Data<TrainingLogger>,
) -> HttpResponse {
    let name = engine.name();
    if let Err(e) = engine.reset_params().await {
        error!("Failed to persist {name} engine defaults to disk: {e}");
        return HttpResponse::InternalServerError().json(ErrorResponse {
            error: format!("Failed to persist defaults to disk: {e}"),
        });
    }

    log_current_params(engine.get_ref(), &training).await;
    info!("{name} engine params reset to defaults via POST /{name}/config/reset");
    HttpResponse::Ok()
        .json(serde_json::json!({"status": "ok", "message": "Parameters reset to defaults"}))
}

/// Record the engine's current params in the params history.
async fn log_current_params<E: SnakeEngine>(engine: &E, training: &TrainingLogger) {
    let params = engine.get_params().await;
    if let Some(hash) = params_hash(&params)
        && let Ok(json) = serde_json::to_string(&params)
    {
        training.log_params_set(engine.name(), hash, json);
    }
}

#[utoipa::path(
    get,
    path = "/{engine}/config/history",
    tag = "Config",
    params(("engine" = String, Path, description = "Engine name, e.g. `standard`")),
    security(("api_key" = [])),
    responses(
        (status = 200, description = "Params sets the engine has run, newest first", body = ParamsHistoryResponse),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Database error", body = ErrorResponse)
    )
)]
pub async fn handle_config_history<E: SnakeEngine + 'static>(
    engine: Data<E>,
    pool: Data<SqlitePool>,
) -> HttpResponse {
    match db::get_params_sets(&pool, engine.name()).await {
        Ok(history) => HttpResponse::Ok().json(history),
        Err(error) => HttpResponse::InternalServerError().json(ErrorResponse { error }),
    }
}

#[cfg(test)]
mod tests {
    use super::{GameSource, params_hash, request_source};
    use actix_web::test::TestRequest;

    #[test]
    fn request_source_reads_user_agent() {
        let arena = TestRequest::default()
            .insert_header(("User-Agent", "BattlesnakeArena/1.0"))
            .to_http_request();
        assert_eq!(request_source(&arena), GameSource::OfficialArena);
        let bare = TestRequest::default().to_http_request();
        assert_eq!(request_source(&bare), GameSource::Unknown);
    }

    #[test]
    fn params_hash_is_stable_and_detects_changes() {
        let first = serde_json::json!({"eval_area_weight": 10});
        let changed = serde_json::json!({"eval_area_weight": 11});

        assert_eq!(params_hash(&first), params_hash(&first.clone()));
        assert_ne!(params_hash(&first), params_hash(&changed));
    }
}
