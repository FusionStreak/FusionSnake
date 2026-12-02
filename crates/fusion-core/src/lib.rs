use core::future::Future;
use fusion_models::{Battlesnake, Board, Game};
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::path::PathBuf;
use utoipa::ToSchema;

/// Directory where engines keep persistent runtime state by default.
///
/// This is the directory holding the SQLite database named by `DATABASE_URL`,
/// so engine files live next to the DB on whatever volume persists it. Falls
/// back to `./data` when `DATABASE_URL` is unset or not a file-backed SQLite URL.
#[must_use]
pub fn data_dir() -> PathBuf {
    data_dir_from(std::env::var("DATABASE_URL").ok().as_deref())
}

fn data_dir_from(database_url: Option<&str>) -> PathBuf {
    let fallback = || PathBuf::from("./data");
    let Some(rest) = database_url.and_then(|url| url.strip_prefix("sqlite:")) else {
        return fallback();
    };
    let rest = rest.strip_prefix("//").unwrap_or(rest);
    let file = rest.split('?').next().unwrap_or_default();
    if file.is_empty() || file == ":memory:" {
        return fallback();
    }
    match PathBuf::from(file).parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.to_path_buf(),
        _ => PathBuf::from("."),
    }
}

#[cfg(test)]
mod data_dir_tests {
    use super::data_dir_from;
    use std::path::PathBuf;

    #[test]
    fn uses_directory_of_sqlite_file() {
        let cases = [
            ("sqlite:/data/fusion_snake.db", "/data"),
            ("sqlite:./data/fusion_snake.db", "./data"),
            ("sqlite:///srv/state/db.sqlite", "/srv/state"),
            ("sqlite://./data/db.sqlite?mode=rwc", "./data"),
            ("sqlite:fusion_snake.db", "."),
        ];
        for (url, expected) in cases {
            assert_eq!(data_dir_from(Some(url)), PathBuf::from(expected), "{url}");
        }
    }

    #[test]
    fn falls_back_to_local_data_dir() {
        for url in [None, Some("sqlite::memory:"), Some("postgres://x/y")] {
            assert_eq!(data_dir_from(url), PathBuf::from("./data"), "{url:?}");
        }
    }
}

/// All observable features captured during a single move decision.
/// Returned alongside the chosen move so callers can log it for ML training.
#[derive(Debug, Clone, Serialize)]
pub struct MoveFeatures {
    // ── turn state ───────────────────────────────────────────────────────────
    pub turn: i32,
    pub health: u32,
    pub length: u32,
    pub head_x: i8,
    pub head_y: i8,
    // ── board ────────────────────────────────────────────────────────────────
    pub board_width: u8,
    pub board_height: u8,
    pub num_snakes: usize,
    pub num_food: usize,
    pub num_hazards: usize,
    pub hazard_damage_per_turn: u32,
    // ── competition ──────────────────────────────────────────────────────────
    pub max_enemy_length: u32,
    pub min_enemy_length: u32,
    /// `you.length - max_enemy_length`; negative means we are at a disadvantage.
    pub length_advantage: i32,
    // ── search metadata ──────────────────────────────────────────────────────
    pub chosen_move: &'static str,
    pub search_depth: u8,
    pub eval_score: i32,
    pub search_time_ms: u64,
}

pub struct EngineMoveDecision {
    pub chosen_move: &'static str,
    pub features: MoveFeatures,
}

/// Snake appearance reported on an engine's Battlesnake info endpoint.
#[derive(Debug, Clone, Copy)]
pub struct EngineInfo {
    pub color: &'static str,
    pub head: &'static str,
    pub tail: &'static str,
}

/// Shared contract every engine must implement to integrate with FusionSnake.
pub trait SnakeEngine {
    type Params: Clone + Send + Sync + Serialize + DeserializeOwned + ToSchema + 'static;

    /// Construct and initialize an engine instance with loaded runtime state.
    fn prime() -> Self
    where
        Self: Sized;

    /// Stable engine identifier. Used as the engine's route prefix
    /// (`/<name>/move`), in logs, and to attribute stats and training data.
    fn name(&self) -> &'static str;

    /// Snake appearance for this engine's Battlesnake info endpoint.
    fn info(&self) -> EngineInfo;

    /// Compute a move and return training features for this turn.
    fn get_move<'a>(
        &'a self,
        game: &'a Game,
        turn: i32,
        board: &'a Board,
        you: &'a Battlesnake,
    ) -> impl Future<Output = EngineMoveDecision> + Send + 'a;

    /// Read current engine-specific heuristic/configuration parameters.
    fn get_params(&self) -> impl Future<Output = Self::Params> + Send;

    /// Validate, persist, and apply engine parameters.
    fn set_params(
        &self,
        new_params: Self::Params,
    ) -> impl Future<Output = Result<(), String>> + Send;

    /// Reset engine parameters to defaults and persist them.
    fn reset_params(&self) -> impl Future<Output = Result<(), String>> + Send;
}
