//! Background worker that fills the Arena tables. Never panics; failures are logged and retried
//! with backoff (see [`db::record_arena_retry`]).

use super::ArenaConfig;
use super::client::{ArenaClient, ArenaError};
use super::parse::{self, GameStatus};
use crate::db;
use log::{debug, warn};
use sqlx::SqlitePool;
use std::collections::HashMap;
use std::time::{Duration, Instant};
use tokio::sync::mpsc::Receiver;
use tokio::time::{MissedTickBehavior, interval, sleep};

/// Games fetched per `pending_arena_games` page.
const PAGE_SIZE: i64 = 100;

/// How long the worker waits between its steps.
#[derive(Debug, Clone, Copy)]
pub struct Timing {
    /// Wait after an `/end` nudge, so the Arena has finished writing the game.
    pub nudge_delay: Duration,
    /// Time between full sweeps (ratings, then pending games).
    pub sweep_interval: Duration,
    /// Gap between consecutive Arena requests in a sweep.
    pub fetch_gap: Duration,
    /// How long the set of leaderboards a snake is entered in is reused.
    pub leaderboard_cache: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            nudge_delay: Duration::from_secs(10),
            sweep_interval: Duration::from_mins(15),
            fetch_gap: Duration::from_secs(1),
            leaderboard_cache: Duration::from_hours(6),
        }
    }
}

struct Worker {
    client: ArenaClient,
    config: ArenaConfig,
    pool: SqlitePool,
    timing: Timing,
    /// Engine -> our Arena snake name, learned from leaderboard entry games.
    our_names: HashMap<String, String>,
    /// Engine -> (when fetched, leaderboard ids the snake has an entry in).
    entered: HashMap<String, (Instant, Vec<String>)>,
}

/// Runs forever: a full sweep every [`Timing::sweep_interval`] (the first immediately), and a
/// pending-games sweep shortly after each nudge from `/end`.
pub async fn run(
    client: ArenaClient,
    config: ArenaConfig,
    pool: SqlitePool,
    mut rx: Receiver<(String, String)>,
    timing: Timing,
) {
    let mut worker = Worker {
        client,
        config,
        pool,
        timing,
        our_names: HashMap::new(),
        entered: HashMap::new(),
    };
    let mut ticker = interval(timing.sweep_interval);
    ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            nudge = rx.recv() => {
                let Some((engine, game_id)) = nudge else {
                    debug!("Arena queue closed; worker stopping");
                    return;
                };
                debug!("Arena nudge for {engine}/{game_id}");
                sleep(timing.nudge_delay).await;
                // Games that ended during the wait are covered by this sweep.
                while rx.try_recv().is_ok() {}
                worker.enrich_pending().await;
            }
            _ = ticker.tick() => {
                // Ratings first: they teach `our_names`, which legacy games without `you_id` need.
                worker.refresh_all_ratings().await;
                worker.enrich_pending().await;
            }
        }
    }
}

impl Worker {
    /// Fetches every Arena game that is due, a page at a time, in one pass from oldest to newest.
    async fn enrich_pending(&mut self) {
        let now = time::OffsetDateTime::now_utc().unix_timestamp();
        let mut after: Option<db::PendingArenaGame> = None;
        loop {
            let page =
                match db::pending_arena_games(&self.pool, now, after.as_ref(), PAGE_SIZE).await {
                    Ok(page) => page,
                    Err(e) => {
                        warn!("Arena sweep: {e}");
                        return;
                    }
                };
            let Some(last) = page.last().cloned() else {
                return;
            };
            for game in &page {
                if self.enrich_game(game, now).await {
                    sleep(self.timing.fetch_gap).await;
                }
            }
            after = Some(last);
        }
    }

    /// Fetches one game and stores what it learned. Returns `false` if it made no request.
    async fn enrich_game(&self, game: &db::PendingArenaGame, now: i64) -> bool {
        let (engine, id) = (&game.engine, &game.game_id);
        let our_name = self.our_names.get(engine).map(String::as_str);
        if game.you_id.is_none() && our_name.is_none() {
            // A legacy game could not find us in the final frame yet. Leave it without a row so it
            // is fetched once the ratings refresh has learned our Arena name.
            debug!("Arena game {engine}/{id}: our name is not known yet; skipped");
            return false;
        }
        let retry = |why: String| async move {
            match db::record_arena_retry(&self.pool, engine, id, now).await {
                Ok(GameStatus::Failed) => warn!("Arena game {engine}/{id}: {why}; giving up"),
                Ok(_) => warn!("Arena game {engine}/{id}: {why}; will retry"),
                Err(e) => warn!("Arena game {engine}/{id}: {why}; {e}"),
            }
        };
        match self.client.get_json(&format!("/api/games/{id}")).await {
            Ok(json) => match parse::parse_game(&json, game.you_id.as_deref(), our_name) {
                Ok(facts) if facts.status == GameStatus::Pending => {
                    retry("not complete yet".to_owned()).await;
                }
                Ok(facts) => {
                    if let Err(e) = db::upsert_arena_game(&self.pool, engine, id, &facts).await {
                        warn!("Arena game {engine}/{id}: {e}");
                    }
                }
                Err(e) => retry(e).await,
            },
            Err(ArenaError::NotFound) => {
                if let Err(e) = db::mark_arena_game_missing(&self.pool, engine, id).await {
                    warn!("Arena game {engine}/{id}: {e}");
                }
            }
            Err(ArenaError::Http(e)) => retry(e).await,
        }
        true
    }

    async fn refresh_all_ratings(&mut self) {
        let mut snakes: Vec<(String, String)> = self
            .config
            .snakes
            .iter()
            .map(|(e, s)| (e.clone(), s.clone()))
            .collect();
        snakes.sort();
        for (engine, snake) in snakes {
            self.refresh_ratings(&engine, &snake).await;
        }
    }

    /// Stores ratings and leaderboard placements for one snake in every leaderboard it entered.
    async fn refresh_ratings(&mut self, engine: &str, snake: &str) {
        let cached = self
            .entered
            .get(engine)
            .filter(|(at, _)| at.elapsed() < self.timing.leaderboard_cache)
            .map(|(_, ids)| ids.clone());
        let (candidates, from_cache) = match cached {
            Some(ids) => (ids, true),
            None => match self.fetch_leaderboards().await {
                Some(ids) => (ids, false),
                None => return,
            },
        };

        let mut entered = Vec::new();
        for lb in candidates {
            if self.refresh_leaderboard(engine, snake, &lb).await {
                entered.push(lb);
            }
            sleep(self.timing.fetch_gap).await;
        }
        if !from_cache {
            self.entered
                .insert(engine.to_owned(), (Instant::now(), entered));
        }
    }

    /// Fetches and stores the leaderboard list. Returns the leaderboard ids, or `None` on failure.
    async fn fetch_leaderboards(&self) -> Option<Vec<String>> {
        let lbs = match self.client.get_json("/api/leaderboards").await {
            Ok(json) => parse::parse_leaderboards(&json),
            Err(ArenaError::NotFound) => Err("not found".to_owned()),
            Err(ArenaError::Http(e)) => Err(e),
        };
        let lbs = match lbs {
            Ok(lbs) => lbs,
            Err(e) => {
                warn!("Arena leaderboards: {e}");
                return None;
            }
        };
        if let Err(e) = db::upsert_leaderboards(&self.pool, &lbs).await {
            warn!("Arena leaderboards: {e}");
        }
        Some(lbs.into_iter().map(|lb| lb.id).collect())
    }

    /// Refreshes one leaderboard entry. Returns `false` if the snake has no entry there.
    async fn refresh_leaderboard(&mut self, engine: &str, snake: &str, lb: &str) -> bool {
        let entry = format!("/api/leaderboards/{lb}/entries/{snake}");
        match self.client.get_json(&format!("{entry}/ratings")).await {
            Ok(json) => match parse::parse_ratings(&json) {
                Ok(ratings) => {
                    if let Err(e) = db::upsert_ratings(&self.pool, engine, &ratings).await {
                        warn!("Arena ratings {engine}/{lb}: {e}");
                    }
                }
                Err(e) => warn!("Arena ratings {engine}/{lb}: {e}"),
            },
            Err(ArenaError::NotFound) => return false,
            Err(ArenaError::Http(e)) => {
                warn!("Arena ratings {engine}/{lb}: {e}");
                // Unknown, so keep it: the next sweep tries again.
                return true;
            }
        }

        sleep(self.timing.fetch_gap).await;
        let games = match self
            .client
            .get_json(&format!("{entry}/games?status=finished&limit=50"))
            .await
        {
            Ok(json) => parse::parse_entry_games(&json, snake),
            Err(ArenaError::NotFound) => Err("not found".to_owned()),
            Err(ArenaError::Http(e)) => Err(e),
        };
        match games {
            Ok(games) => {
                if let Err(e) =
                    db::set_arena_placements(&self.pool, engine, &games.placements).await
                {
                    warn!("Arena placements {engine}/{lb}: {e}");
                }
                if let Some(name) = games.our_name {
                    self.our_names.insert(engine.to_owned(), name);
                }
            }
            Err(e) => warn!("Arena entry games {engine}/{lb}: {e}"),
        }
        true
    }
}
