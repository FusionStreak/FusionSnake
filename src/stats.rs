//! In-memory tracking of active games.
//!
//! Aggregate stats are now stored in `SQLite` (see [`crate::db`]).  This module
//! only tracks games that are currently in progress so `/end` can compute
//! per-game totals (turns survived, food eaten). Each game also remembers the
//! hash of the engine params it started with, so a result is credited to those
//! params even if they are changed mid-game.

use log::{info, warn};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use fusion_models::{GameSource, GameType};

/// Tracks a currently active game.
#[derive(Debug, Clone)]
pub struct ActiveGame {
    /// Last turn number we participated in.
    pub last_turn: u32,
    /// When the game started.
    pub started_at: time::OffsetDateTime,
    /// Starting length of our snake.
    pub starting_length: u32,
    /// Highest length reached during the game.
    pub max_length_reached: u32,
    /// Where the game request originated from.
    pub source: GameSource,
    /// The game mode, from the ruleset.
    pub game_type: GameType,
    /// Number of snakes on the board at the start (2 for a Duel).
    pub player_count: u32,
    /// Hash of the engine params in effect when the game started.
    pub params_hash: Option<u64>,
}

/// Picks the params hash an outcome is credited to: the hash captured when the
/// game started, falling back to the current hash for untracked games (for
/// example after a server restart).
#[must_use]
pub fn outcome_params_hash(tracked: Option<&ActiveGame>, current: Option<u64>) -> Option<u64> {
    tracked.and_then(|g| g.params_hash).or(current)
}

/// Identifies one of our snakes in one game: `(engine name, game id)`.
///
/// Keyed by engine as well as game so two of our engines playing in the
/// same game are tracked independently.
pub type ActiveGameKey = (&'static str, String);

/// Type alias for shared active games state.
pub type ActiveGames = Arc<Mutex<HashMap<ActiveGameKey, ActiveGame>>>;

/// Create a new shared active games tracker.
pub fn create_active_games() -> ActiveGames {
    Arc::new(Mutex::new(HashMap::new()))
}

/// Clean up stale games that haven't been updated in a while.
/// Games older than the specified duration (in seconds) will be removed.
pub fn cleanup_stale_games(active_games: &ActiveGames, max_age_seconds: i64) {
    if let Ok(mut games) = active_games.lock() {
        let now = time::OffsetDateTime::now_utc();
        let initial_count = games.len();

        games.retain(|(engine, game_id), game| {
            let age = now - game.started_at;
            if age.whole_seconds() > max_age_seconds {
                warn!(
                    "Cleaning up stale game {game_id} (engine={engine}, age: {} seconds)",
                    age.whole_seconds()
                );
                false
            } else {
                true
            }
        });

        let removed = initial_count - games.len();
        if removed > 0 {
            info!("Cleaned up {removed} stale games");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(started_at: time::OffsetDateTime) -> ActiveGame {
        ActiveGame {
            last_turn: 0,
            started_at,
            starting_length: 3,
            max_length_reached: 3,
            source: GameSource::Custom,
            game_type: GameType::Standard,
            player_count: 2,
            params_hash: Some(1),
        }
    }

    #[test]
    fn outcome_uses_hash_captured_at_start() {
        let tracked = game(time::OffsetDateTime::now_utc());
        assert_eq!(outcome_params_hash(Some(&tracked), Some(2)), Some(1));
    }

    #[test]
    fn untracked_game_falls_back_to_current_hash() {
        assert_eq!(outcome_params_hash(None, Some(2)), Some(2));
    }

    #[test]
    fn tracked_game_without_hash_falls_back_to_current() {
        let mut tracked = game(time::OffsetDateTime::now_utc());
        tracked.params_hash = None;
        assert_eq!(outcome_params_hash(Some(&tracked), Some(2)), Some(2));
    }

    #[test]
    fn cleanup_removes_only_games_past_max_age() {
        let games = create_active_games();
        let now = time::OffsetDateTime::now_utc();
        {
            let mut map = games.lock().unwrap();
            map.insert(
                ("standard", "old".to_string()),
                game(now - time::Duration::seconds(120)),
            );
            map.insert(
                ("standard", "new".to_string()),
                game(now - time::Duration::seconds(10)),
            );
        }

        cleanup_stale_games(&games, 60);

        let map = games.lock().unwrap();
        assert!(!map.contains_key(&("standard", "old".to_string())));
        assert!(map.contains_key(&("standard", "new".to_string())));
    }
}
