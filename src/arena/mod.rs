//! Battlesnake Arena integration: configuration, the HTTP client and the background worker that
//! stores facts about our Arena games, ratings and leaderboards.

pub mod client;
pub mod parse;
pub mod worker;

use sqlx::SqlitePool;
use std::collections::HashMap;
use std::fmt;
use tokio::sync::mpsc;

/// Arena API base URL.
pub const BASE_URL: &str = "https://arena.battlesnake.com";

/// Nudges buffered before new ones are dropped. A dropped nudge only delays enrichment until the
/// next sweep.
const QUEUE_CAPACITY: usize = 64;

/// User-Agent sent on every Arena request.
pub const USER_AGENT: &str = concat!(
    "FusionSnake/",
    env!("CARGO_PKG_VERSION"),
    " (FusionStreak; +https://github.com/FusionStreak/FusionSnake)"
);

/// Arena credentials and the mapping from engine name to Arena snake id.
#[derive(Clone)]
pub struct ArenaConfig {
    pub token: String,
    /// Engine name -> Arena account snake UUID.
    pub snakes: HashMap<String, String>,
}

impl fmt::Debug for ArenaConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ArenaConfig")
            .field("token", &"<redacted>")
            .field("snakes", &self.snakes)
            .finish()
    }
}

impl ArenaConfig {
    /// Reads `ARENA_API_TOKEN` and `ARENA_SNAKES`. Returns `Ok(None)` when the token is unset or empty.
    ///
    /// # Errors
    /// Returns a message if `ARENA_SNAKES` is malformed or names an unknown engine.
    pub fn from_env(engines: &[&str]) -> Result<Option<Self>, String> {
        let token = std::env::var("ARENA_API_TOKEN").unwrap_or_default();
        let token = token.trim();
        if token.is_empty() {
            return Ok(None);
        }
        let raw = std::env::var("ARENA_SNAKES").unwrap_or_default();
        Ok(Some(Self {
            token: token.to_string(),
            snakes: parse_snakes(&raw, engines)?,
        }))
    }
}

/// Hands finished Arena games to the worker. Never blocks.
#[derive(Clone)]
pub struct ArenaQueue(mpsc::Sender<(String, String)>);

impl ArenaQueue {
    /// Asks the worker to fetch pending games soon. Dropped if the queue is full.
    pub fn nudge(&self, engine: &str, game_id: &str) {
        match self.0.try_send((engine.to_owned(), game_id.to_owned())) {
            Ok(()) => {}
            Err(mpsc::error::TrySendError::Full(_)) => {
                log::debug!("Arena queue full; {engine}/{game_id} waits for the next sweep");
            }
            Err(mpsc::error::TrySendError::Closed(_)) => {
                log::warn!("Arena worker stopped; {engine}/{game_id} not queued");
            }
        }
    }
}

/// Spawns the Arena worker and returns the queue `/end` nudges.
///
/// # Errors
/// Returns a message (never containing the token) if the HTTP client cannot be built.
pub fn start(config: ArenaConfig, pool: SqlitePool) -> Result<ArenaQueue, String> {
    let client = client::ArenaClient::new(BASE_URL, &config.token)?;
    let (tx, rx) = mpsc::channel(QUEUE_CAPACITY);
    tokio::spawn(worker::run(
        client,
        config,
        pool,
        rx,
        worker::Timing::default(),
    ));
    Ok(ArenaQueue(tx))
}

fn is_uuid(s: &str) -> bool {
    s.len() == 36
        && s.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_hexdigit(),
        })
}

/// Parses comma-separated `engine=<uuid>` pairs.
///
/// # Errors
/// Returns a message for a missing `=`, an unknown engine or a malformed UUID.
pub fn parse_snakes(raw: &str, engines: &[&str]) -> Result<HashMap<String, String>, String> {
    let mut out = HashMap::new();
    for pair in raw.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let (engine, id) = pair
            .split_once('=')
            .ok_or_else(|| format!("ARENA_SNAKES entry '{pair}' must be engine=<uuid>"))?;
        let (engine, id) = (engine.trim(), id.trim());
        if !engines.contains(&engine) {
            return Err(format!("ARENA_SNAKES names unknown engine '{engine}'"));
        }
        if !is_uuid(id) {
            return Err(format!(
                "ARENA_SNAKES id for '{engine}' is not a valid UUID"
            ));
        }
        out.insert(engine.to_string(), id.to_string());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_engine_snake_pairs() {
        let m = parse_snakes(
            " standard=52bbc1d4-c9b2-47c8-8952-7e05339bbf9b ,",
            &["standard"],
        )
        .unwrap();
        assert_eq!(m["standard"], "52bbc1d4-c9b2-47c8-8952-7e05339bbf9b");
    }
    #[test]
    fn empty_snakes_is_empty_map() {
        assert!(parse_snakes("", &["standard"]).unwrap().is_empty());
    }
    #[test]
    fn rejects_unknown_engine() {
        assert!(parse_snakes("nope=52bbc1d4-c9b2-47c8-8952-7e05339bbf9b", &["standard"]).is_err());
    }
    #[test]
    fn rejects_bad_uuid() {
        assert!(parse_snakes("standard=not-a-uuid", &["standard"]).is_err());
    }
    #[test]
    fn rejects_missing_equals() {
        assert!(parse_snakes("standard", &["standard"]).is_err());
    }
    #[test]
    fn user_agent_names_fusionstreak() {
        assert!(USER_AGENT.contains("FusionStreak"));
    }
    #[test]
    fn debug_redacts_token() {
        let c = ArenaConfig {
            token: "secret123".into(),
            snakes: HashMap::new(),
        };
        assert!(!format!("{c:?}").contains("secret123"));
    }
}
