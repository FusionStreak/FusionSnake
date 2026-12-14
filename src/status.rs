//! Public status endpoints: server info and games currently in progress.

use actix_web::HttpResponse;
use actix_web::web::{Data, Query};
use serde::Deserialize;
use utoipa::IntoParams;

use crate::engine_registry::EngineRegistry;
use crate::responses::{ActiveGameRecord, ActiveGamesResponse, EngineStatus, StatusResponse};
use crate::stats::ActiveGames;
use crate::{auth, db};

/// When the server process started.
#[derive(Debug, Clone, Copy)]
pub struct ServerStart(pub time::OffsetDateTime);

/// Build the `/status` payload from the given snapshot of server state.
#[must_use]
pub fn build_status(
    start: time::OffsetDateTime,
    now: time::OffsetDateTime,
    auth_enabled: bool,
    engines: &[(&'static str, Option<u64>)],
    active_games: &ActiveGames,
) -> StatusResponse {
    let mut counts: std::collections::HashMap<&'static str, usize> =
        std::collections::HashMap::new();
    if let Ok(games) = active_games.lock() {
        for (engine, _) in games.keys() {
            *counts.entry(engine).or_default() += 1;
        }
    }
    StatusResponse {
        version: env!("CARGO_PKG_VERSION"),
        started_at: db::format_timestamp(start),
        uptime_seconds: (now - start).whole_seconds().max(0),
        auth_enabled,
        engines: engines
            .iter()
            .map(|&(name, hash)| EngineStatus {
                name: name.to_string(),
                params_hash: hash.map(db::format_params_hash),
                active_games: counts.get(name).copied().unwrap_or(0),
            })
            .collect(),
    }
}

/// List active games (optionally for one engine), newest first.
#[must_use]
pub fn snapshot_active_games(games: &ActiveGames, engine: Option<&str>) -> ActiveGamesResponse {
    let mut entries: Vec<_> = games.lock().map_or_else(
        |_| Vec::new(),
        |g| {
            g.iter()
                .filter(|((name, _), _)| engine.is_none_or(|e| e == *name))
                .map(|((name, id), game)| (*name, id.clone(), game.clone()))
                .collect()
        },
    );
    entries.sort_by_key(|e| std::cmp::Reverse(e.2.started_at));
    let data: Vec<ActiveGameRecord> = entries
        .into_iter()
        .map(|(name, game_id, game)| ActiveGameRecord {
            engine: name.to_string(),
            game_id,
            source: game.source,
            game_type: game.game_type,
            player_count: game.player_count,
            last_turn: game.last_turn,
            started_at: db::format_timestamp(game.started_at),
            params_hash: game.params_hash.map(db::format_params_hash),
        })
        .collect();
    ActiveGamesResponse {
        count: data.len(),
        data,
    }
}

/// Query for `GET /status/active-games`.
#[derive(Deserialize, IntoParams)]
pub struct ActiveGamesQuery {
    /// Restrict to one engine (e.g. `standard`).
    engine: Option<String>,
}

#[utoipa::path(
    get,
    path = "/status",
    tag = "Status",
    responses((status = 200, description = "Server status", body = StatusResponse))
)]
pub async fn handle_status(
    start: Data<ServerStart>,
    engines: Data<EngineRegistry>,
    active_games: Data<ActiveGames>,
) -> HttpResponse {
    let hashes = engines.statuses().await;
    HttpResponse::Ok().json(build_status(
        start.0,
        time::OffsetDateTime::now_utc(),
        auth::is_enabled(),
        &hashes,
        &active_games,
    ))
}

#[utoipa::path(
    get,
    path = "/status/active-games",
    tag = "Status",
    params(ActiveGamesQuery),
    responses((status = 200, description = "Games in progress, newest first", body = ActiveGamesResponse))
)]
pub async fn handle_active_games(
    active_games: Data<ActiveGames>,
    query: Query<ActiveGamesQuery>,
) -> HttpResponse {
    HttpResponse::Ok().json(snapshot_active_games(
        &active_games,
        query.engine.as_deref(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stats::{ActiveGame, create_active_games};
    use fusion_models::{GameSource, GameType};

    fn t(secs: i64) -> time::OffsetDateTime {
        time::OffsetDateTime::from_unix_timestamp(1_800_000_000 + secs).unwrap()
    }

    fn game(started: i64, hash: Option<u64>) -> ActiveGame {
        ActiveGame {
            last_turn: 3,
            started_at: t(started),
            starting_length: 3,
            max_length_reached: 3,
            source: GameSource::Custom,
            game_type: GameType::Standard,
            player_count: 2,
            params_hash: hash,
        }
    }

    fn tracker() -> ActiveGames {
        let active = create_active_games();
        {
            let mut g = active.lock().unwrap();
            g.insert(("standard", "old".into()), game(10, Some(1)));
            g.insert(("standard", "new".into()), game(20, None));
            g.insert(("other", "x".into()), game(15, None));
        }
        active
    }

    #[test]
    fn status_reports_auth_disabled() {
        let s = build_status(
            t(0),
            t(60),
            false,
            &[("standard", Some(0xa))],
            &create_active_games(),
        );
        assert!(!s.auth_enabled);
        assert_eq!(s.uptime_seconds, 60);
        assert_eq!(
            s.engines[0].params_hash.as_deref(),
            Some("000000000000000a")
        );
    }

    #[test]
    fn status_counts_active_games_per_engine() {
        let s = build_status(t(0), t(1), true, &[("standard", None)], &tracker());
        assert_eq!(s.engines[0].active_games, 2);
        assert!(s.engines[0].params_hash.is_none());
    }

    #[test]
    fn snapshot_filters_by_engine_and_sorts_newest_first() {
        let active = tracker();
        let all = snapshot_active_games(&active, None);
        assert_eq!(all.count, 3);
        assert_eq!(all.data[0].game_id, "new");
        let std = snapshot_active_games(&active, Some("standard"));
        assert_eq!(std.count, 2);
        assert_eq!(std.data[1].game_id, "old");
        assert_eq!(std.data[1].params_hash.as_deref(), Some("0000000000000001"));
    }

    #[test]
    fn snapshot_of_empty_tracker_is_empty() {
        assert_eq!(snapshot_active_games(&create_active_games(), None).count, 0);
    }
}
