//! Async training-data collector backed by `SQLite`.
//!
//! Every call to `/move` produces a [`MoveFeatures`] and every `/end` produces
//! a game outcome.  Both are written to the `turns` and `outcomes` tables via
//! the shared `SqlitePool` from [`crate::db`].
//!
//! Writes are fire-and-forget: the handler spawns a Tokio task that does the
//! async insert so the HTTP response is never delayed by disk I/O.

use sqlx::SqlitePool;

use fusion_core::MoveFeatures;

use crate::db;
use crate::db::OutcomeRecord;

/// Cheap-to-clone handle for asynchronously recording training data.
#[derive(Clone)]
pub struct TrainingLogger {
    pool: SqlitePool,
}

impl TrainingLogger {
    /// Wrap an existing pool.
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    /// Fire-and-forget: insert a turn record in the background.
    pub fn log_turn(&self, engine: &'static str, game_id: String, features: MoveFeatures) {
        let pool = self.pool.clone();
        tokio::spawn(async move {
            db::insert_turn(&pool, engine, &game_id, &features).await;
        });
    }

    /// Fire-and-forget: insert the game outcome in the background.
    pub fn log_outcome(&self, engine: &'static str, game_id: String, outcome: OutcomeRecord) {
        let pool = self.pool.clone();
        tokio::spawn(async move {
            db::insert_outcome(&pool, engine, &game_id, outcome).await;
        });
    }

    /// Fire-and-forget: update the engine's aggregate `game_stats` row.
    pub fn log_game_stats(
        &self,
        engine: &'static str,
        turns: u32,
        food_eaten: u32,
        won: bool,
        is_draw: bool,
    ) {
        let pool = self.pool.clone();
        tokio::spawn(async move {
            db::record_game(&pool, engine, turns, food_eaten, won, is_draw).await;
        });
    }

    /// Fire-and-forget: record the first sighting of an engine params set.
    pub fn log_params_set(&self, engine: &'static str, params_hash: u64, params_json: String) {
        let pool = self.pool.clone();
        tokio::spawn(async move {
            db::insert_params_set(
                &pool,
                engine,
                &db::format_params_hash(params_hash),
                &params_json,
            )
            .await;
        });
    }
}
