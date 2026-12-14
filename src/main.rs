use actix_cors::Cors;
use actix_web::web::{Data, get};
use actix_web::{App, HttpResponse, HttpServer, middleware, web};
use fusion_models::{GameSource, GameType};
use log::{debug, info};
use serde::Deserialize;
use sqlx::SqlitePool;
use std::env;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};
use utoipa::OpenApi;
use utoipa::openapi::security::{ApiKey as ApiKeyScheme, ApiKeyValue, SecurityScheme};

mod arena;
mod auth;
mod dashboard;
mod db;
mod engine_registry;
mod engine_routes;
mod logged_json;
mod logic;
mod responses;
mod stats;
mod status;
mod training;

use stats::create_active_games;
use training::TrainingLogger;

// Middleware to add security headers to every response
use actix_web::Error;
use actix_web::dev::{Service, ServiceRequest, ServiceResponse, Transform};
use futures_util::future::LocalBoxFuture;
use std::future::{Ready, ready};

pub struct SecurityHeaders;

impl<S, B> Transform<S, ServiceRequest> for SecurityHeaders
where
    S: Service<ServiceRequest, Response = ServiceResponse<B>, Error = Error>,
    S::Future: 'static,
    B: 'static,
{
    type Response = ServiceResponse<B>;
    type Error = Error;
    type InitError = ();
    type Transform = SecurityHeadersMiddleware<S>;
    type Future = Ready<Result<Self::Transform, Self::InitError>>;

    fn new_transform(&self, service: S) -> Self::Future {
        ready(Ok(SecurityHeadersMiddleware { service }))
    }
}

pub struct SecurityHeadersMiddleware<S> {
    service: S,
}

impl<S, B> Service<ServiceRequest> for SecurityHeadersMiddleware<S>
where
    S: Service<ServiceRequest, Response = ServiceResponse<B>, Error = Error>,
    S::Future: 'static,
    B: 'static,
{
    type Response = ServiceResponse<B>;
    type Error = Error;
    type Future = LocalBoxFuture<'static, Result<Self::Response, Self::Error>>;

    actix_web::dev::forward_ready!(service);

    fn call(&self, req: ServiceRequest) -> Self::Future {
        let csp = dashboard::csp_for_path(req.path());
        let fut = self.service.call(req);

        Box::pin(async move {
            let mut res = fut.await?;
            let headers = res.headers_mut();

            headers.insert(
                actix_web::http::header::SERVER,
                actix_web::http::header::HeaderValue::from_static("FusionSnake"),
            );
            headers.insert(
                actix_web::http::header::X_CONTENT_TYPE_OPTIONS,
                actix_web::http::header::HeaderValue::from_static("nosniff"),
            );
            headers.insert(
                actix_web::http::header::X_FRAME_OPTIONS,
                actix_web::http::header::HeaderValue::from_static("DENY"),
            );
            headers.insert(
                actix_web::http::header::REFERRER_POLICY,
                actix_web::http::header::HeaderValue::from_static("no-referrer"),
            );
            headers.insert(
                actix_web::http::header::HeaderName::from_static("x-xss-protection"),
                actix_web::http::header::HeaderValue::from_static("0"),
            );
            headers.insert(
                actix_web::http::header::CONTENT_SECURITY_POLICY,
                actix_web::http::header::HeaderValue::from_static(csp),
            );
            headers.insert(
                actix_web::http::header::STRICT_TRANSPORT_SECURITY,
                actix_web::http::header::HeaderValue::from_static(
                    "max-age=31536000; includeSubDomains",
                ),
            );

            Ok(res)
        })
    }
}

// ---------------------------------------------------------------------------
// Stats endpoints
// ---------------------------------------------------------------------------

#[derive(Deserialize, utoipa::IntoParams)]
struct EngineQuery {
    /// Restrict to one engine (e.g. `standard`). Omit to aggregate all engines.
    engine: Option<String>,
}

#[utoipa::path(
    get,
    path = "/stats",
    tag = "Stats",
    params(EngineQuery),
    responses(
        (status = 200, description = "Aggregate game statistics", body = responses::StatsResponse),
        (status = 500, description = "Database error", body = responses::ErrorResponse)
    )
)]
async fn handle_stats(pool: Data<SqlitePool>, query: web::Query<EngineQuery>) -> HttpResponse {
    match db::get_stats(&pool, query.engine.as_deref()).await {
        Ok(stats) => HttpResponse::Ok().json(stats),
        Err(msg) => {
            HttpResponse::InternalServerError().json(responses::ErrorResponse { error: msg })
        }
    }
}

// ---------------------------------------------------------------------------
// Training data & stats-history query endpoints
// ---------------------------------------------------------------------------

#[derive(Deserialize, utoipa::IntoParams)]
struct TurnsQuery {
    /// Filter by engine (e.g. `standard`).
    engine: Option<String>,
    /// Filter by game ID.
    game_id: Option<String>,
    /// Maximum number of records (default: 100, max: 1000).
    limit: Option<i64>,
    /// Offset for pagination.
    offset: Option<i64>,
}

#[utoipa::path(
    get,
    path = "/training/turns",
    tag = "Training",
    params(TurnsQuery),
    security(("api_key" = [])),
    responses(
        (status = 200, description = "Paginated turn feature records", body = responses::PaginatedTurns),
        (status = 401, description = "Unauthorized", body = responses::ErrorResponse),
        (status = 500, description = "Database error", body = responses::ErrorResponse)
    )
)]
async fn handle_training_turns(
    _key: auth::ApiKey,
    pool: Data<SqlitePool>,
    query: web::Query<TurnsQuery>,
) -> HttpResponse {
    let limit = query.limit.unwrap_or(100).min(1000);
    let offset = query.offset.unwrap_or(0);
    match db::get_turns(
        &pool,
        query.engine.as_deref(),
        query.game_id.as_deref(),
        limit,
        offset,
    )
    .await
    {
        Ok(data) => HttpResponse::Ok().json(data),
        Err(msg) => {
            HttpResponse::InternalServerError().json(responses::ErrorResponse { error: msg })
        }
    }
}

#[derive(Deserialize, utoipa::IntoParams)]
struct OutcomesQuery {
    /// Filter by engine (e.g. `standard`).
    engine: Option<String>,
    /// Maximum number of records (default: 100, max: 1000).
    limit: Option<i64>,
    /// Offset for pagination.
    offset: Option<i64>,
}

#[utoipa::path(
    get,
    path = "/training/outcomes",
    tag = "Training",
    params(OutcomesQuery),
    security(("api_key" = [])),
    responses(
        (status = 200, description = "Paginated game outcome records", body = responses::PaginatedOutcomes),
        (status = 401, description = "Unauthorized", body = responses::ErrorResponse),
        (status = 500, description = "Database error", body = responses::ErrorResponse)
    )
)]
async fn handle_training_outcomes(
    _key: auth::ApiKey,
    pool: Data<SqlitePool>,
    query: web::Query<OutcomesQuery>,
) -> HttpResponse {
    let limit = query.limit.unwrap_or(100).min(1000);
    let offset = query.offset.unwrap_or(0);
    match db::get_outcomes(&pool, query.engine.as_deref(), limit, offset).await {
        Ok(data) => HttpResponse::Ok().json(data),
        Err(msg) => {
            HttpResponse::InternalServerError().json(responses::ErrorResponse { error: msg })
        }
    }
}

#[utoipa::path(
    get,
    path = "/training/summary",
    tag = "Training",
    params(EngineQuery),
    security(("api_key" = [])),
    responses(
        (status = 200, description = "Aggregate training data summary", body = responses::TrainingSummary),
        (status = 401, description = "Unauthorized", body = responses::ErrorResponse)
    )
)]
async fn handle_training_summary(
    _key: auth::ApiKey,
    pool: Data<SqlitePool>,
    query: web::Query<EngineQuery>,
) -> HttpResponse {
    HttpResponse::Ok().json(db::get_training_summary(&pool, query.engine.as_deref()).await)
}

#[derive(Deserialize, utoipa::IntoParams)]
struct HistoryQuery {
    /// Filter by engine (e.g. `standard`).
    engine: Option<String>,
    /// Filter by game source.
    source: Option<GameSource>,
    /// Filter by game type.
    game_type: Option<GameType>,
    /// Filter by the number of snakes at the start of the game (2 for Duels).
    players: Option<u32>,
    /// Maximum number of records (default: 100, max: 1000).
    limit: Option<i64>,
}

#[utoipa::path(
    get,
    path = "/stats/history",
    tag = "Stats",
    params(HistoryQuery),
    responses(
        (status = 200, description = "Per-game stats with cumulative aggregates", body = responses::PaginatedStatsHistory),
        (status = 401, description = "Unauthorized", body = responses::ErrorResponse),
        (status = 500, description = "Database error", body = responses::ErrorResponse)
    )
)]
async fn handle_stats_history(
    pool: Data<SqlitePool>,
    query: web::Query<HistoryQuery>,
) -> HttpResponse {
    let limit = query.limit.unwrap_or(100).min(1000);
    let filter = db::OutcomeFilter {
        engine: query.engine.as_deref(),
        source: query.source.map(GameSource::as_str),
        game_type: query.game_type.map(GameType::as_str),
        player_count: query.players,
        params_hash: None,
    };
    match db::get_stats_history(&pool, &filter, limit).await {
        Ok(data) => HttpResponse::Ok().json(data),
        Err(msg) => {
            HttpResponse::InternalServerError().json(responses::ErrorResponse { error: msg })
        }
    }
}

#[derive(Deserialize, utoipa::IntoParams)]
struct ParamsQuery {
    /// Filter by engine (e.g. `standard`).
    engine: Option<String>,
    /// Filter by game source.
    source: Option<GameSource>,
    /// Filter by game type.
    game_type: Option<GameType>,
    /// Filter by the number of snakes at the start of the game (2 for Duels).
    players: Option<u32>,
    /// Ignore the engine version when grouping (default: false).
    merge_versions: Option<bool>,
}

#[utoipa::path(
    get,
    path = "/stats/params",
    tag = "Stats",
    params(ParamsQuery),
    responses(
        (status = 200, description = "Win/loss results per params set", body = responses::ParamsComparisonResponse),
        (status = 400, description = "Invalid query parameter", body = responses::ErrorResponse),
        (status = 500, description = "Database error", body = responses::ErrorResponse)
    )
)]
async fn handle_params_comparison(
    pool: Data<SqlitePool>,
    query: web::Query<ParamsQuery>,
) -> HttpResponse {
    let filter = db::OutcomeFilter {
        engine: query.engine.as_deref(),
        source: query.source.map(GameSource::as_str),
        game_type: query.game_type.map(GameType::as_str),
        player_count: query.players,
        params_hash: None,
    };
    match db::get_params_comparison(&pool, &filter, query.merge_versions.unwrap_or(false)).await {
        Ok(data) => HttpResponse::Ok().json(data),
        Err(msg) => {
            HttpResponse::InternalServerError().json(responses::ErrorResponse { error: msg })
        }
    }
}

#[derive(Deserialize, utoipa::IntoParams)]
struct DeathsQuery {
    /// Filter by engine (e.g. `standard`).
    engine: Option<String>,
    /// Filter by game source.
    source: Option<GameSource>,
    /// Filter by game type.
    game_type: Option<GameType>,
    /// Filter by the number of snakes at the start of the game (2 for Duels).
    players: Option<u32>,
    /// Filter by params hash (16 hex digits).
    params_hash: Option<String>,
}

#[utoipa::path(
    get,
    path = "/stats/deaths",
    tag = "Stats",
    params(DeathsQuery),
    responses(
        (status = 200, description = "Death causes and turns in Arena games", body = responses::DeathStats),
        (status = 400, description = "Invalid query parameter", body = responses::ErrorResponse),
        (status = 500, description = "Database error", body = responses::ErrorResponse)
    )
)]
async fn handle_stats_deaths(
    pool: Data<SqlitePool>,
    query: web::Query<DeathsQuery>,
) -> HttpResponse {
    let filter = db::OutcomeFilter {
        engine: query.engine.as_deref(),
        source: query.source.map(GameSource::as_str),
        game_type: query.game_type.map(GameType::as_str),
        player_count: query.players,
        params_hash: query.params_hash.as_deref(),
    };
    match db::get_death_stats(&pool, &filter).await {
        Ok(data) => HttpResponse::Ok().json(data),
        Err(msg) => {
            log::error!("{msg}");
            HttpResponse::InternalServerError().json(responses::ErrorResponse { error: msg })
        }
    }
}

#[derive(Deserialize, utoipa::IntoParams)]
struct RatingQuery {
    /// Filter by engine (e.g. `standard`).
    engine: Option<String>,
    /// Filter by game source. Only `official_arena` has ratings.
    source: Option<GameSource>,
    /// Filter by the leaderboard's game type.
    game_type: Option<GameType>,
    /// Filter by the leaderboard's snakes per game (2 for Duels).
    players: Option<u32>,
}

#[utoipa::path(
    get,
    path = "/stats/rating",
    tag = "Stats",
    params(RatingQuery),
    responses(
        (status = 200, description = "Arena rating history per leaderboard", body = responses::RatingSeriesResponse),
        (status = 400, description = "Invalid query parameter", body = responses::ErrorResponse),
        (status = 500, description = "Database error", body = responses::ErrorResponse)
    )
)]
async fn handle_stats_rating(
    pool: Data<SqlitePool>,
    query: web::Query<RatingQuery>,
) -> HttpResponse {
    let filter = db::OutcomeFilter {
        engine: query.engine.as_deref(),
        source: query.source.map(GameSource::as_str),
        game_type: query.game_type.map(GameType::as_str),
        player_count: query.players,
        params_hash: None,
    };
    match db::get_rating_series(&pool, &filter).await {
        Ok(data) => HttpResponse::Ok().json(data),
        Err(msg) => {
            log::error!("{msg}");
            HttpResponse::InternalServerError().json(responses::ErrorResponse { error: msg })
        }
    }
}

// ---------------------------------------------------------------------------
// OpenAPI specification
// ---------------------------------------------------------------------------

struct SecurityAddon;

impl utoipa::Modify for SecurityAddon {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        if let Some(components) = openapi.components.as_mut() {
            components.add_security_scheme(
                "api_key",
                SecurityScheme::ApiKey(ApiKeyScheme::Header(ApiKeyValue::new("X-API-Key"))),
            );
        }
    }
}

#[allow(clippy::needless_for_each)]
#[derive(OpenApi)]
#[openapi(
    info(
        title = "FusionSnake API",
        description = "Battlesnake bot with ML training data collection and statistics",
        version = "0.1.0",
        license(name = "MIT")
    ),
    paths(
        engine_routes::handle_info,
        engine_routes::handle_start,
        engine_routes::handle_move,
        engine_routes::handle_end,
        engine_routes::handle_get_config,
        engine_routes::handle_set_config,
        engine_routes::handle_reset_config,
        engine_routes::handle_config_history,
        handle_stats,
        handle_stats_history,
        handle_params_comparison,
        handle_stats_deaths,
        handle_stats_rating,
        handle_training_turns,
        handle_training_outcomes,
        handle_training_summary,
        status::handle_status,
        status::handle_active_games,
    ),
    components(schemas(
        responses::InfoResponse,
        responses::MoveResponse,
        responses::ErrorResponse,
        responses::StatsResponse,
        responses::TurnRecord,
        responses::OutcomeRecord,
        responses::StatsHistoryRecord,
        responses::PaginatedTurns,
        responses::PaginatedOutcomes,
        responses::PaginatedStatsHistory,
        responses::ParamsComparisonRow,
        responses::ParamsComparisonResponse,
        responses::DeathCauseCount,
        responses::TurnBucket,
        responses::DeathStats,
        responses::RatingPointRecord,
        responses::RatingSeries,
        responses::RatingSeriesResponse,
        responses::TrainingAverages,
        responses::TrainingSummary,
        responses::ParamsSetRecord,
        responses::ParamsHistoryResponse,
        responses::StatusResponse,
        responses::EngineStatus,
        responses::ActiveGameRecord,
        responses::ActiveGamesResponse,
        fusion_models::GameState,
        fusion_models::Game,
        fusion_models::Ruleset,
        fusion_models::RulesetSettings,
        fusion_models::RoyaleSettings,
        fusion_models::SquadSettings,
        fusion_models::Board,
        fusion_models::Battlesnake,
        fusion_models::Customization,
        fusion_models::Coord,
    )),
    modifiers(&SecurityAddon),
    tags(
        (name = "Battlesnake API", description = "Battlesnake endpoints; each engine is its own snake at /{engine}"),
        (name = "Stats", description = "Game statistics and history"),
        (name = "Status", description = "Server and active-game status"),
        (name = "Training", description = "ML training data endpoints (API key required)"),
        (name = "Config", description = "Runtime engine parameter tuning at /{engine}/config (API key required)")
    )
)]
struct ApiDoc;

async fn handle_openapi(engines: Data<engine_registry::EngineRegistry>) -> HttpResponse {
    let mut openapi = ApiDoc::openapi();
    engines.merge_openapi(&mut openapi);
    HttpResponse::Ok().json(openapi)
}

// ---------------------------------------------------------------------------
// Server entry-point
// ---------------------------------------------------------------------------

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    let port = env::var("PORT")
        .ok()
        .and_then(|p| p.parse::<u16>().ok())
        .unwrap_or(6666);

    // Initialize JSON logging
    let log_level = env::var("RUST_LOG").unwrap_or_else(|_| "info".to_string());

    tracing_subscriber::registry()
        .with(tracing_subscriber::fmt::layer().json())
        .with(tracing_subscriber::EnvFilter::new(log_level))
        .init();

    info!("Starting Battlesnake Server on port {port}...");

    // Initialize SQLite pool, active-game tracker, and training logger
    let pool = db::init().await;
    let active_games = create_active_games();
    let server_start = status::ServerStart(time::OffsetDateTime::now_utc());
    let training_logger = TrainingLogger::new(pool.clone());
    let engines = engine_registry::EngineRegistry::prime();
    engines.record_params_sets(&pool).await;

    let arena_queue = match arena::ArenaConfig::from_env(&engines.names()) {
        Ok(Some(config)) => {
            info!(
                "Arena enrichment enabled for {} snake(s)",
                config.snakes.len()
            );
            match arena::start(config, pool.clone()) {
                Ok(queue) => Some(queue),
                Err(e) => {
                    log::error!("Invalid Arena configuration: {e}");
                    std::process::exit(1);
                }
            }
        }
        Ok(None) => {
            info!("ARENA_API_TOKEN not set; Arena enrichment disabled");
            None
        }
        Err(e) => {
            log::error!("Invalid Arena configuration: {e}");
            std::process::exit(1);
        }
    };

    HttpServer::new(move || {
        // Configure CORS to allow requests from any origin
        let cors = Cors::default()
            .allow_any_origin()
            .allowed_methods(vec!["GET", "POST", "OPTIONS"])
            .allowed_headers(vec![
                actix_web::http::header::CONTENT_TYPE,
                actix_web::http::header::HeaderName::from_static("x-api-key"),
            ])
            .max_age(3600);

        App::new()
            .app_data(Data::new(pool.clone()))
            .app_data(Data::new(active_games.clone()))
            .app_data(Data::new(training_logger.clone()))
            .app_data(Data::new(engines.clone()))
            .app_data(Data::new(server_start))
            .app_data(Data::new(arena_queue.clone()))
            .app_data(
                web::JsonConfig::default()
                    .limit(262_144) // 256 KB
                    .error_handler(|err, req| {
                        let message = match &err {
                            actix_web::error::JsonPayloadError::ContentType => {
                                debug!("Invalid Content-Type: expected application/json");
                                "Content-Type must be application/json".to_string()
                            }
                            actix_web::error::JsonPayloadError::Deserialize(e) => {
                                debug!("Failed to deserialize JSON on {}: {e}", req.path());
                                "Invalid request body".to_string()
                            }
                            actix_web::error::JsonPayloadError::Payload(_) => {
                                debug!("Failed to read request body {err}");
                                "Failed to read request body".to_string()
                            }
                            _ => "Bad request".to_string(),
                        };
                        actix_web::error::InternalError::from_response(
                            err,
                            HttpResponse::BadRequest()
                                .json(responses::ErrorResponse { error: message }),
                        )
                        .into()
                    }),
            )
            .wrap(cors)
            .wrap(middleware::Logger::default())
            .wrap(SecurityHeaders)
            // Battlesnake API + config, one scope per engine: /<engine>/...
            .configure(|cfg| engines.configure(cfg))
            // Stats & training data
            .route("/stats", get().to(handle_stats))
            .route("/stats/history", get().to(handle_stats_history))
            .route("/stats/params", get().to(handle_params_comparison))
            .route("/stats/deaths", get().to(handle_stats_deaths))
            .route("/stats/rating", get().to(handle_stats_rating))
            .route("/training/turns", get().to(handle_training_turns))
            .route("/training/outcomes", get().to(handle_training_outcomes))
            .route("/training/summary", get().to(handle_training_summary))
            .route("/status", get().to(status::handle_status))
            .route(
                "/status/active-games",
                get().to(status::handle_active_games),
            )
            // Embedded dashboard SPA (not part of the API, absent from OpenAPI)
            .configure(dashboard::configure)
            // OpenAPI spec
            .route("/api-doc/openapi.json", get().to(handle_openapi))
    })
    .bind(("0.0.0.0", port))?
    .run()
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use actix_web::test as awt;

    #[actix_web::test]
    async fn security_headers_apply_the_dashboard_csp_only_under_dashboard() {
        let app = awt::init_service(
            App::new()
                .wrap(SecurityHeaders)
                .route("/stats", get().to(|| async { HttpResponse::Ok().finish() }))
                .configure(dashboard::configure),
        )
        .await;
        let csp = |res: &actix_web::dev::ServiceResponse<_>| {
            res.headers()
                .get("content-security-policy")
                .unwrap()
                .to_str()
                .unwrap()
                .to_owned()
        };
        let api = awt::call_service(&app, awt::TestRequest::get().uri("/stats").to_request()).await;
        assert_eq!(csp(&api), "default-src 'none'");
        let dash = awt::call_service(
            &app,
            awt::TestRequest::get().uri("/dashboard/").to_request(),
        )
        .await;
        assert!(csp(&dash).contains("script-src 'self'"));
    }
}
