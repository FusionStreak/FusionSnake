//! Typed API response structures for `OpenAPI` documentation.
//!
//! Every HTTP response has a corresponding struct here so that `utoipa` can
//! generate accurate `OpenAPI` schemas.

use serde::Serialize;
use utoipa::ToSchema;

use fusion_models::{GameSource, GameType};

// ---------------------------------------------------------------------------
// Battlesnake API responses
// ---------------------------------------------------------------------------

/// Snake metadata returned by `GET /<engine>`.
#[derive(Serialize, ToSchema)]
pub struct InfoResponse {
    /// Battlesnake API version.
    pub apiversion: &'static str,
    /// Author of this Battlesnake.
    pub author: &'static str,
    /// Hex colour code.
    pub color: &'static str,
    /// Head customisation identifier.
    pub head: &'static str,
    /// Tail customisation identifier.
    pub tail: &'static str,
    /// Bot version string.
    pub version: &'static str,
}

/// Move decision returned by `POST /<engine>/move`.
#[derive(Serialize, ToSchema)]
pub struct MoveResponse {
    /// The chosen direction: `"up"`, `"down"`, `"left"`, or `"right"`.
    #[serde(rename = "move")]
    pub chosen_move: &'static str,
}

// ---------------------------------------------------------------------------
// Common
// ---------------------------------------------------------------------------

/// Generic error envelope.
#[derive(Serialize, ToSchema)]
pub struct ErrorResponse {
    /// Human-readable error description.
    pub error: String,
}

// ---------------------------------------------------------------------------
// Stats responses
// ---------------------------------------------------------------------------

/// Aggregate game statistics returned by `GET /stats`.
#[derive(Serialize, ToSchema)]
pub struct StatsResponse {
    pub total_games: i64,
    pub wins: i64,
    pub losses: i64,
    pub draws: i64,
    /// Win percentage formatted to one decimal place (e.g. `"63.2"`).
    pub win_rate: String,
    pub total_turns: i64,
    /// Average turns per game, one decimal place.
    pub average_turns: String,
    pub longest_game: i64,
    pub shortest_game: i64,
    pub total_food_eaten: i64,
    /// Average food eaten per game, one decimal place.
    pub average_food_eaten: String,
    /// RFC 3339 timestamp of the last completed game, or `null`.
    pub last_played: Option<String>,
}

/// Per-game stats with running cumulative aggregates.
#[derive(Serialize, ToSchema)]
pub struct StatsHistoryRecord {
    /// Engine that played this game.
    pub engine: String,
    pub game_id: String,
    pub won: bool,
    pub is_draw: bool,
    pub total_turns: i64,
    pub total_food_eaten: i64,
    /// Where the game originated (e.g. `"official"`, `"official_arena"`, `"custom"`, `"unknown"`).
    pub source: GameSource,
    /// The game mode, from the ruleset (`"standard"`, `"solo"`, `"battle_royal"`, `"constrictor"`, `"unknown"`).
    /// Duels are `"standard"`; tell them apart with `player_count`.
    pub game_type: GameType,
    /// Number of snakes at the start of the game (2 for a Duel), or `null` if not recorded.
    pub player_count: Option<i64>,
    /// Maximum snake length reached in the game.
    pub max_length_reached: i64,
    /// RFC 3339 timestamp.
    pub recorded_at: String,
    /// Params hash the game was played with (16 hex digits), or `null` for legacy rows.
    pub params_hash: Option<String>,
    /// Engine version that played the game, or `null` for legacy rows.
    pub engine_version: Option<String>,
    /// Our finishing place in an Arena game (1 = winner), or `null` if not fetched.
    pub placement: Option<i64>,
    /// Turn our snake died on, or `null` if it survived or the game was not fetched.
    pub death_turn: Option<i64>,
    /// Arena's cause of our snake's death (e.g. `"snake-collision"`), or `null`.
    pub death_cause: Option<String>,
    /// Arena rating after this game, or `null` if no rating point matches it.
    pub rating_after: Option<f64>,
    /// Rating change from the previous point in the same season, or `null`.
    pub rating_delta: Option<f64>,
    pub cumulative_wins: i64,
    pub cumulative_games: i64,
    /// Cumulative win rate formatted to one decimal place.
    pub cumulative_win_rate: String,
}

/// Results for one params set, from `/stats/params`.
#[derive(Serialize, ToSchema)]
pub struct ParamsComparisonRow {
    pub engine: String,
    /// Params hash (16 hex digits), or `null` for games with no recorded params.
    pub params_hash: Option<String>,
    /// Engine version, or `null` when versions are merged or unknown.
    pub engine_version: Option<String>,
    pub games: i64,
    pub wins: i64,
    pub losses: i64,
    pub draws: i64,
    /// Win percentage, 0 to 100.
    pub win_rate: f64,
    pub avg_turns: f64,
    pub avg_max_length: f64,
    /// Average Arena placement, or `null` if no game has one.
    pub avg_placement: Option<f64>,
    /// Average Arena rating change per game, or `null` if no game has one.
    pub avg_rating_delta: Option<f64>,
    /// RFC 3339 timestamp of the first game.
    pub first_played: String,
    /// RFC 3339 timestamp of the last game.
    pub last_played: String,
}

/// Params comparison, most recently played first.
#[derive(Serialize, ToSchema)]
pub struct ParamsComparisonResponse {
    pub data: Vec<ParamsComparisonRow>,
    pub count: usize,
}

/// Paginated stats history.
#[derive(Serialize, ToSchema)]
pub struct PaginatedStatsHistory {
    pub data: Vec<StatsHistoryRecord>,
    pub count: usize,
}

/// Number of deaths with one cause.
#[derive(Serialize, ToSchema)]
pub struct DeathCauseCount {
    /// Arena's death cause (e.g. `"snake-collision"`).
    pub cause: String,
    pub count: i64,
}

/// Number of deaths in a 25-turn range.
#[derive(Serialize, ToSchema)]
pub struct TurnBucket {
    /// First turn of the range (a multiple of 25).
    pub start: i64,
    pub count: i64,
}

/// How our snakes die in Arena games, from `/stats/deaths`.
#[derive(Serialize, ToSchema)]
pub struct DeathStats {
    /// Arena games with complete facts.
    pub games: i64,
    /// Games our snake survived to the end.
    pub survived: i64,
    /// Deaths per cause, most common first.
    pub causes: Vec<DeathCauseCount>,
    /// Deaths per 25-turn range, earliest first. Empty ranges are left out.
    pub turn_buckets: Vec<TurnBucket>,
}

/// One point of an Arena rating history.
#[derive(Serialize, ToSchema)]
pub struct RatingPointRecord {
    /// RFC 3339 timestamp of the rated game.
    pub at: String,
    pub season_id: String,
    /// Displayed rating after the game.
    pub rating: f64,
    /// Smoothed rating after the game.
    pub smoothed: f64,
    /// Change from the previous point in the same season, or `null` for a season's first point.
    pub delta: Option<f64>,
    /// Our game that produced this point, or `null` if it is not in `outcomes`.
    pub game_id: Option<String>,
    /// Params hash that game was played with, or `null`.
    pub params_hash: Option<String>,
}

/// Rating history of one engine on one Arena leaderboard.
#[derive(Serialize, ToSchema)]
pub struct RatingSeries {
    /// Engine whose snake is rated.
    pub engine: String,
    pub leaderboard_id: String,
    /// Leaderboard name (e.g. `"Duels"`).
    pub name: String,
    pub game_type: GameType,
    /// Snakes per game on this leaderboard.
    pub players: i64,
    /// Points, oldest first.
    pub points: Vec<RatingPointRecord>,
}

/// Arena rating histories, from `/stats/rating`.
#[derive(Serialize, ToSchema)]
pub struct RatingSeriesResponse {
    pub series: Vec<RatingSeries>,
}

// ---------------------------------------------------------------------------
// Training data responses
// ---------------------------------------------------------------------------

/// A single turn's feature snapshot from the training data.
#[derive(Serialize, ToSchema)]
pub struct TurnRecord {
    pub id: i64,
    /// Engine that played this game.
    pub engine: String,
    pub game_id: String,
    pub turn: i32,
    pub health: i64,
    pub length: i64,
    pub head_x: i32,
    pub head_y: i32,
    pub board_width: i32,
    pub board_height: i32,
    pub num_snakes: i64,
    pub num_food: i64,
    pub num_hazards: i64,
    pub hazard_damage_per_turn: i64,
    pub max_enemy_length: i64,
    pub min_enemy_length: i64,
    pub length_advantage: i32,
    pub chosen_move: String,
    pub search_depth: i32,
    pub eval_score: i32,
    pub search_time_ms: i64,
    /// RFC 3339 timestamp.
    pub recorded_at: String,
}

/// A completed game's outcome.
#[derive(Serialize, ToSchema)]
pub struct OutcomeRecord {
    /// Engine that played this game.
    pub engine: String,
    pub game_id: String,
    pub won: bool,
    pub is_draw: bool,
    pub total_turns: i64,
    pub total_food_eaten: i64,
    /// Where the game originated (e.g. `"official"`, `"official_arena"`, `"custom"`, `"unknown"`).
    pub source: GameSource,
    /// The game mode, from the ruleset (`"standard"`, `"solo"`, `"battle_royal"`, `"constrictor"`, `"unknown"`).
    /// Duels are `"standard"`; tell them apart with `player_count`.
    pub game_type: GameType,
    /// Number of snakes at the start of the game (2 for a Duel), or `null` if not recorded.
    pub player_count: Option<i64>,
    /// Maximum snake length reached in the game.
    pub max_length_reached: i64,
    /// Hash of the engine params live when the game ended. `null` for older games.
    pub params_hash: Option<String>,
    /// Server version that played the game. `null` for older games.
    pub engine_version: Option<String>,
    /// Our finishing place in an Arena game (1 = winner), or `null` if not fetched.
    pub placement: Option<i64>,
    /// Turn our snake died on, or `null` if it survived or the game was not fetched.
    pub death_turn: Option<i64>,
    /// Arena's cause of our snake's death (e.g. `"snake-collision"`), or `null`.
    pub death_cause: Option<String>,
    /// Arena rating after this game, or `null` if no rating point matches it.
    pub rating_after: Option<f64>,
    /// Rating change from the previous point in the same season, or `null`.
    pub rating_delta: Option<f64>,
    /// RFC 3339 timestamp.
    pub recorded_at: String,
}

/// Paginated list of turn records.
#[derive(Serialize, ToSchema)]
pub struct PaginatedTurns {
    pub data: Vec<TurnRecord>,
    pub count: usize,
}

/// Paginated list of game outcomes.
#[derive(Serialize, ToSchema)]
pub struct PaginatedOutcomes {
    pub data: Vec<OutcomeRecord>,
    pub count: usize,
}

/// Averaged feature values across a subset of turns (overall, won, or lost games).
#[derive(Serialize, ToSchema)]
pub struct TrainingAverages {
    pub total_turns: i64,
    pub avg_health: f64,
    pub avg_length: f64,
    pub avg_search_depth: f64,
    pub avg_eval_score: f64,
    pub avg_search_time_ms: f64,
    pub avg_length_advantage: f64,
}

/// Training data summary with per-category averages.
#[derive(Serialize, ToSchema)]
pub struct TrainingSummary {
    pub total_games: i64,
    pub total_turns: i64,
    pub overall: Option<TrainingAverages>,
    pub won_games: Option<TrainingAverages>,
    pub lost_games: Option<TrainingAverages>,
}

/// One params set an engine has run, with when it was first seen and last activated.
#[derive(Serialize, ToSchema)]
pub struct ParamsSetRecord {
    /// Hash of the params, as stored in `outcomes.params_hash`.
    pub params_hash: String,
    /// The full params document.
    #[schema(value_type = Object)]
    pub params: serde_json::Value,
    /// RFC 3339 timestamp of first sighting.
    pub first_seen: String,
    /// RFC 3339 timestamp of the most recent time these params became active.
    pub last_activated: String,
}

/// Params history for one engine, most recently activated first.
#[derive(Serialize, ToSchema)]
pub struct ParamsHistoryResponse {
    pub data: Vec<ParamsSetRecord>,
    pub count: usize,
}

// ---------------------------------------------------------------------------
// Status
// ---------------------------------------------------------------------------

/// Per-engine runtime status.
#[derive(Serialize, ToSchema)]
pub struct EngineStatus {
    /// Engine name (route prefix).
    pub name: String,
    /// Hash of the engine's current params, as 16 hex digits.
    pub params_hash: Option<String>,
    /// Games currently in progress for this engine.
    pub active_games: usize,
}

/// Server status returned by `GET /status`.
#[derive(Serialize, ToSchema)]
pub struct StatusResponse {
    /// Server version.
    pub version: &'static str,
    /// When the server started (UTC).
    pub started_at: String,
    /// Seconds since the server started.
    pub uptime_seconds: i64,
    /// Whether `API_KEY` authentication is enabled.
    pub auth_enabled: bool,
    /// Status of each registered engine.
    pub engines: Vec<EngineStatus>,
}

/// A game currently in progress.
#[derive(Serialize, ToSchema)]
pub struct ActiveGameRecord {
    /// Engine playing the game.
    pub engine: String,
    /// Battlesnake game id.
    pub game_id: String,
    /// Where the game originated.
    pub source: GameSource,
    /// Game mode.
    pub game_type: GameType,
    /// Number of snakes at the start of the game (2 for a Duel).
    pub player_count: u32,
    /// Last turn seen.
    pub last_turn: u32,
    /// When the game started (UTC).
    pub started_at: String,
    /// Hash of the params the game started with, as 16 hex digits.
    pub params_hash: Option<String>,
}

/// Active games returned by `GET /status/active-games`.
#[derive(Serialize, ToSchema)]
pub struct ActiveGamesResponse {
    /// Active games, newest first.
    pub data: Vec<ActiveGameRecord>,
    /// Number of games in `data`.
    pub count: usize,
}
