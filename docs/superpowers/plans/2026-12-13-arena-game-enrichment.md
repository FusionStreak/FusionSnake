# Arena Game Enrichment Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Record our placement, death turn/cause and Arena rating for every Arena game, and show them in the stats API and dashboard.

**Architecture:** A new `src/arena/` module holds a token-authenticated HTTP client, pure parsers for Arena JSON, and one background worker. `/end` nudges the worker over a channel; a 15-minute timer sweeps unenriched games and refreshes ratings. All storage is in SQLite (`arena_games`, `arena_ratings`, `arena_leaderboards`, plus `outcomes.you_id`), and the stats queries `LEFT JOIN` it.

**Tech Stack:** Rust 2024, Actix Web 4, sqlx 0.9 (SQLite), tokio, reqwest (new), Svelte 5 + layerchart dashboard.

**Spec:** `docs/superpowers/specs/2026-12-13-arena-game-enrichment-design.md`

## Global Constraints

- Every Arena request sends `Authorization: Bearer <ARENA_API_TOKEN>` and `User-Agent: FusionSnake/<CARGO_PKG_VERSION> (FusionStreak; +https://github.com/FusionStreak/FusionSnake)`, including public endpoints.
- `ARENA_API_TOKEN` unset disables all Arena fetching. Nothing else changes.
- `ARENA_SNAKES` = comma-separated `engine=<uuid>` pairs. Unknown engine names or malformed UUIDs abort startup.
- The token is never logged, returned or sent to the dashboard.
- No Arena I/O in `/start`, `/move` or `/end`.
- Store only facts about our own snake. Opponent data is read during a fetch and discarded.
- Arena base URL: `https://arena.battlesnake.com`.
- Only `outcomes.source = 'official_arena'` rows are enriched.
- `429` waits for `Retry-After` (seconds; default 60 if absent). Game `404` sets `status = 'missing'` and is not retried.
- Schema changes go in `db.rs` `run_migrations()`, idempotent (`CREATE TABLE IF NOT EXISTS`, `has_column()`).
- All SQL lives in `db.rs`.
- New endpoints need `#[utoipa::path]`, an `ApiDoc` entry and `ToSchema` response types in `responses.rs`. New `/stats` endpoints are public (no API key).
- `clippy::pedantic` with `-D warnings`. Integer conversions use `From`/`TryFrom`.
- Conventional Commits. Work on branch `feat/arena-enrichment` (the renamed player-count branch; both land in one PR).
- Every task ends with these passing: `cargo +1.100.0 fmt --all -- --check`, `SKIP_DASHBOARD_BUILD=1 cargo +1.100.0 clippy --workspace --all-targets --all-features --locked -- -D warnings`, and `SKIP_DASHBOARD_BUILD=1 RUSTFLAGS="-D warnings" cargo test --workspace --all-features --locked`. The `+1.100.0` is needed because the local 1.100.1 toolchain is missing rustfmt and clippy.
- Dashboard tasks also pass `(cd dashboard && pnpm check && pnpm test && pnpm build)`.

## Review Focus

1. **Our snake's ID not found in `LastFrame.Snakes`** (legacy rows with no `you_id`, name changed). Expect `status = 'complete'` with all our fields `NULL`, and no panic. Test in Task 3: `parse_game_without_match_leaves_fields_null`.
2. **A game still running when fetched** (`Game.Status` not `"complete"`, `LastFrame` absent before turn 0). Expect `status = 'pending'` and a retry on the next sweep. Test in Task 3: `parse_game_running_is_pending`, and in Task 4: `pending_games_include_pending_status`.
3. **Draws and ties** (several snakes die on the same last turn, or nobody survives). Expect a shared placement. Test in Task 3: `placement_ties_share_rank`.
4. **A ratings window that overlaps stored points** (every refresh returns mostly known points). Expect an upsert with no duplicates and no errors. Test in Task 4: `upsert_ratings_is_idempotent`.
5. **A season boundary in the rating series.** Expect `rating_delta` to be `NULL` at the first point of the new season, never a cross-season jump. Test in Task 6: `rating_delta_resets_per_season`.

---

## File Structure

| File | Responsibility |
| --- | --- |
| `src/arena/mod.rs` (create) | `ArenaConfig` (env parsing), `ArenaQueue` (channel handle), `start()` |
| `src/arena/parse.rs` (create) | Pure parsers: game → `GameFacts`, ratings, leaderboards, entry games; placement algorithm |
| `src/arena/client.rs` (create) | `ArenaClient`: reqwest wrapper, auth and UA headers, 404 and 429 handling |
| `src/arena/worker.rs` (create) | Background loop: nudges, sweep, ratings refresh |
| `src/arena/fixtures/*.json` (create) | Anonymised Arena responses for parser tests |
| `src/db.rs` (modify) | Migrations, `you_id`, arena upserts/queries, joins in stats queries, deaths and rating queries |
| `src/responses.rs` (modify) | New/extended response types |
| `src/main.rs` (modify) | `mod arena`, start the worker, new routes, `ApiDoc` |
| `src/engine_routes.rs` (modify) | Record `you_id`; nudge the queue at `/end` |
| `Cargo.toml`, `deny.toml` (modify) | reqwest; license allow-list if needed |
| `dashboard/src/lib/types.ts`, `query.ts`, `rating.ts` (create), `components/RatingChart.svelte` (create), `components/DeathsPanel.svelte` (create), `RecentGames.svelte`, `ParamsComparison.svelte`, `routes/Overview.svelte` (modify) | Dashboard views |
| `README.md`, `AGENTS.md`, `dashboard/README.md` | Docs |

---

### Task 0: Spec commit

- [ ] **Step 1:** Commit the spec and this plan.

```bash
git add docs/superpowers/specs/2026-12-13-arena-game-enrichment-design.md docs/superpowers/plans/2026-12-13-arena-game-enrichment.md
git commit -m "docs: add Arena game enrichment design and plan"
```

---

### Task 1: Arena config parsing

**Files:**
- Create: `src/arena/mod.rs`
- Modify: `src/main.rs` (add `mod arena;`)

**Interfaces:**
- Produces:
  - `pub struct ArenaConfig { pub token: String, pub snakes: HashMap<String, String> /* engine -> account snake uuid */ }`
  - `pub fn parse_snakes(raw: &str, engines: &[&str]) -> Result<HashMap<String, String>, String>`
  - `impl ArenaConfig { pub fn from_env(engines: &[&str]) -> Result<Option<Self>, String> }`: `Ok(None)` when `ARENA_API_TOKEN` is unset or empty.
  - `pub const USER_AGENT: &str`, built with `concat!("FusionSnake/", env!("CARGO_PKG_VERSION"), " (FusionStreak; +https://github.com/FusionStreak/FusionSnake)")`.
  - `impl fmt::Debug for ArenaConfig` that redacts the token.

- [ ] **Step 1: Write failing tests** in `src/arena/mod.rs` `#[cfg(test)]`:

```rust
#[test]
fn parses_engine_snake_pairs() {
    let m = parse_snakes(" standard=52bbc1d4-c9b2-47c8-8952-7e05339bbf9b ,", &["standard"]).unwrap();
    assert_eq!(m["standard"], "52bbc1d4-c9b2-47c8-8952-7e05339bbf9b");
}
#[test]
fn empty_snakes_is_empty_map() { assert!(parse_snakes("", &["standard"]).unwrap().is_empty()); }
#[test]
fn rejects_unknown_engine() { assert!(parse_snakes("nope=52bbc1d4-c9b2-47c8-8952-7e05339bbf9b", &["standard"]).is_err()); }
#[test]
fn rejects_bad_uuid() { assert!(parse_snakes("standard=not-a-uuid", &["standard"]).is_err()); }
#[test]
fn rejects_missing_equals() { assert!(parse_snakes("standard", &["standard"]).is_err()); }
#[test]
fn user_agent_names_fusionstreak() { assert!(USER_AGENT.contains("FusionStreak")); }
#[test]
fn debug_redacts_token() {
    let c = ArenaConfig { token: "secret123".into(), snakes: HashMap::new() };
    assert!(!format!("{c:?}").contains("secret123"));
}
```

- [ ] **Step 2:** Run `cargo test arena::` and confirm it fails to compile.
- [ ] **Step 3: Implement.** UUID check: 36 chars, hex digits plus hyphens at positions 8, 13, 18 and 23. No new crate.
- [ ] **Step 4:** Run `cargo test arena::` and confirm it passes.
- [ ] **Step 5:** Commit: `feat(arena): parse Arena API config`.

---

### Task 2: Schema, `you_id` and leaderboards table

**Files:**
- Modify: `src/db.rs` (`run_migrations`, `OutcomeRecord`, `insert_outcome`)
- Modify: `src/engine_routes.rs` (`handle_end`)

**Interfaces:**
- Produces:
  - Tables `arena_games`, `arena_ratings` and `arena_leaderboards`, exactly as in the spec's Schema section, created by `async fn create_arena_tables(pool)` called from `run_migrations`.
  - Nullable column `outcomes.you_id TEXT`, added via `has_column`.
  - `OutcomeRecord.you_id: Option<String>`, with `#[must_use] pub fn with_you_id(self, id: String) -> Self`. Note: `OutcomeRecord` is `Copy` today. Drop `Copy` (keep `Clone`) and fix the call sites.
  - Index: `CREATE INDEX IF NOT EXISTS idx_arena_games_created ON arena_games (created_at_us)`.

- [ ] **Step 1: Write failing tests** in `db.rs` tests:

```rust
#[actix_web::test]
async fn arena_tables_migration_is_idempotent() {
    let pool = memory_pool().await;
    run_migrations(&pool).await;
    run_migrations(&pool).await;
    for t in ["arena_games", "arena_ratings", "arena_leaderboards"] {
        let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1")
            .bind(t).fetch_one(&pool).await.unwrap();
        assert_eq!(n, 1, "{t}");
    }
    assert!(has_column(&pool, "outcomes", "you_id").await);
}

#[actix_web::test]
async fn outcome_records_you_id() {
    // insert_outcome with .with_you_id("d72a...".into()); SELECT you_id returns it
}
```

- [ ] **Step 2:** Run the tests and confirm they fail.
- [ ] **Step 3: Implement** the migrations, the field and the bind. In `handle_end`, chain `.with_you_id(game_state.you.id.clone())` onto the `OutcomeRecord`.
- [ ] **Step 4:** Run the tests and confirm they pass.
- [ ] **Step 5:** Commit: `feat(db): add Arena tables and record our per-game snake id`.

---

### Task 3: Arena JSON parsers

**Files:**
- Create: `src/arena/parse.rs`, `src/arena/fixtures/game_complete.json`, `src/arena/fixtures/game_running.json`, `src/arena/fixtures/ratings.json`, `src/arena/fixtures/entry_games.json`, `src/arena/fixtures/leaderboards.json`

**Interfaces:**
- Produces:

```rust
pub enum GameStatus { Complete, Pending }
pub struct GameFacts {
    pub status: GameStatus,
    pub created_at_us: Option<i64>,  // Game.Created parsed from its string
    pub placement: Option<u32>,
    pub death_turn: Option<u32>,
    pub death_cause: Option<String>,
}
pub fn parse_game(json: &serde_json::Value, you_id: Option<&str>, you_name: Option<&str>) -> Result<GameFacts, String>;
pub fn placements(deaths: &[Option<u32>]) -> Vec<u32>;  // None = survived
pub struct RatingPoint { pub created_at_us: i64, pub display_score: f64, pub smoothed_score: f64 }
pub struct Ratings { pub leaderboard_id: String, pub season_id: String, pub points: Vec<RatingPoint> }
pub fn parse_ratings(json: &serde_json::Value) -> Result<Ratings, String>;
pub struct Leaderboard { pub id: String, pub name: String, pub game_type: GameType, pub match_size: u32 }
pub fn parse_leaderboards(json: &serde_json::Value) -> Result<Vec<Leaderboard>, String>;
pub struct EntryGames { pub placements: Vec<(String, u32)> /* (game_id, our placement), finished games only */, pub our_name: Option<String> /* snakes[].name where id == snake_id */ }
pub fn parse_entry_games(json: &serde_json::Value, snake_id: &str) -> Result<EntryGames, String>;
pub fn rfc3339_to_us(s: &str) -> Result<i64, String>;
```

- Matching our snake: first `Snakes[].ID == you_id`, then `Snakes[].Name == you_name`. No match gives `Complete` with `placement`, `death_turn` and `death_cause` all `None`.
- `GameStatus::Complete` iff `Game.Status == "complete"` and `LastFrame` is present.
- Arena `game_type` mapping: `"Standard"` → `GameType::Standard`, `"Royale"` → `BattleRoyal`, `"Constrictor"` → `Constrictor`, `"Solo"` → `Solo`, anything else → `Unknown`. Compare case-insensitively.
- `placements`: a snake's placement is 1 + the number of snakes that outlived it. Survivors (`None`) count as outliving every dead snake. Snakes with equal death turns share a placement.
- `rfc3339_to_us`: enable the `time` crate's `parsing` feature if it isn't already on, and use `well_known::Rfc3339`.

- [ ] **Step 1: Create fixtures.** Use the shapes recorded in the spec's Constraints section. Replace every opponent's `Name` and `Author` with `opponent-1`, `opponent-2`, …; no real third-party names go in the repo. `game_complete.json` reproduces the checked game: 4 snakes, our `ID` `"you-id"` named `FusionSnake`, dead on turn 364 by `self-collision`. One opponent survives, one dies on turn 358, one on turn 102. `Game.Created` is `"1797210732279323"`. `game_running.json` has `Game.Status: "running"` and no `LastFrame`. `ratings.json` has 3 points with season `"s1"`; the 2nd point's `game_created_at` is `"2026-12-14T01:12:12.279323Z"`. `entry_games.json` has 2 games in the entry-games shape (`snakes[].id`, `placement`). `leaderboards.json` holds the 4 real leaderboards (names are public product names and are fine).
- [ ] **Step 2: Write failing tests:**

```rust
#[test] fn parse_game_finds_our_death_and_placement() {
    let f = parse_game(&fixture("game_complete.json"), Some("you-id"), None).unwrap();
    assert!(matches!(f.status, GameStatus::Complete));
    assert_eq!((f.placement, f.death_turn, f.death_cause.as_deref()), (Some(2), Some(364), Some("self-collision")));
    assert_eq!(f.created_at_us, Some(1_797_210_732_279_323));
}
#[test] fn parse_game_falls_back_to_name() { /* you_id None, you_name Some("FusionSnake") → same placement 2 */ }
#[test] fn parse_game_without_match_leaves_fields_null() { /* you_id Some("nope") → Complete, all None */ }
#[test] fn parse_game_running_is_pending() { /* game_running.json → Pending */ }
#[test] fn placement_ties_share_rank() {
    assert_eq!(placements(&[None, Some(364), Some(358), Some(102)]), vec![1, 2, 3, 4]);
    assert_eq!(placements(&[Some(50), Some(50)]), vec![1, 1]);
    assert_eq!(placements(&[None, None, Some(10)]), vec![1, 1, 3]);
}
#[test] fn ratings_points_in_microseconds() { /* 2nd point created_at_us == 1_797_210_732_279_323, season "s1" */ }
#[test] fn leaderboards_map_game_type() { /* Duels 11x11 → (Standard, 2); Royale → BattleRoyal */ }
#[test] fn entry_games_extracts_our_placement_and_name() { /* expected pairs from fixture; our_name == Some("FusionSnake") */ }
```

- [ ] **Step 3:** Run `cargo test arena::parse` and confirm it fails.
- [ ] **Step 4: Implement.** Use `serde_json::Value` navigation or private `Deserialize` structs; either is fine.
- [ ] **Step 5:** Run the tests and confirm they pass.
- [ ] **Step 6:** Commit: `feat(arena): parse Arena game, ratings and leaderboard responses`.

---

### Task 4: Arena DB writes and work queue queries

**Files:** Modify `src/db.rs`

**Interfaces:**
- Consumes: `parse::{GameFacts, GameStatus, Ratings, Leaderboard}` (Task 3).
- Produces:

```rust
pub struct PendingArenaGame { pub engine: String, pub game_id: String, pub you_id: Option<String> }
pub async fn pending_arena_games(pool: &SqlitePool, limit: i64) -> Result<Vec<PendingArenaGame>, String>;
pub async fn upsert_arena_game(pool: &SqlitePool, engine: &str, game_id: &str, facts: &GameFacts) -> Result<(), String>;
pub async fn mark_arena_game_missing(pool: &SqlitePool, engine: &str, game_id: &str) -> Result<(), String>;
pub async fn upsert_ratings(pool: &SqlitePool, engine: &str, ratings: &Ratings) -> Result<u64, String>;  // rows written
pub async fn upsert_leaderboards(pool: &SqlitePool, lbs: &[Leaderboard]) -> Result<(), String>;
pub async fn set_arena_placements(pool: &SqlitePool, engine: &str, placements: &[(String, u32)]) -> Result<(), String>;
```

- `pending_arena_games`: outcomes with `source = 'official_arena'` and either no `arena_games` row or `status = 'pending'`, oldest `recorded_at` first, with their `you_id`.
- `upsert_arena_game` writes `status` as `'complete'` or `'pending'` and `fetched_at` as now. `mark_arena_game_missing` writes `'missing'` with all other fields `NULL`.
- `set_arena_placements` updates `placement` only on existing `arena_games` rows.

- [ ] **Step 1: Write failing tests:**

```rust
#[actix_web::test] async fn pending_games_are_unenriched_arena_outcomes() {
    // outcomes: arena g1 (no row), arena g2 (complete row), custom g3 → returns [g1]
}
#[actix_web::test] async fn pending_games_include_pending_status() { /* g1 row status 'pending' → returned */ }
#[actix_web::test] async fn missing_games_are_not_pending() { /* mark missing → not returned */ }
#[actix_web::test] async fn upsert_ratings_is_idempotent() {
    // same Ratings twice → COUNT(*) == 3
}
#[actix_web::test] async fn entry_placement_overrides_derived() { /* upsert placement 3, set_arena_placements [(g1,2)] → 2 */ }
```

- [ ] **Step 2:** Run the tests and confirm they fail.
- [ ] **Step 3:** Implement with `INSERT … ON CONFLICT … DO UPDATE`.
- [ ] **Step 4:** Run the tests and confirm they pass.
- [ ] **Step 5:** Commit: `feat(db): store Arena game facts, ratings and leaderboards`.

---

### Task 5: HTTP client and worker

**Files:**
- Create: `src/arena/client.rs`, `src/arena/worker.rs`
- Modify: `src/arena/mod.rs` (`ArenaQueue`, `start`), `src/main.rs`, `src/engine_routes.rs` (`handle_end`), `Cargo.toml`, `deny.toml`

**Interfaces:**
- Consumes: Tasks 1, 3 and 4.
- Produces:

```rust
// client.rs
pub enum ArenaError { NotFound, Http(String) }
pub struct ArenaClient { /* reqwest::Client, base_url */ }
impl ArenaClient {
    pub fn new(base_url: &str, token: &str) -> Result<Self, String>;   // default headers: Authorization, User-Agent
    pub async fn get_json(&self, path_and_query: &str) -> Result<serde_json::Value, ArenaError>;
}
// mod.rs
#[derive(Clone)] pub struct ArenaQueue(tokio::sync::mpsc::Sender<(String, String)>); // (engine, game_id)
impl ArenaQueue { pub fn nudge(&self, engine: &str, game_id: &str); }  // try_send; drop on full
pub fn start(config: ArenaConfig, pool: SqlitePool) -> ArenaQueue;   // spawns worker::run
```

- reqwest: `default-features = false, features = ["json", "rustls-tls-webpki-roots"]` (with webpki-roots the Docker image needs no CA bundle). Mark the `Authorization` header value sensitive. A request timeout of 15 s is fine.
- `get_json` on `429` sleeps for `Retry-After` (default 60 s), then retries the same request, up to 3 attempts. `404` returns `NotFound`. Other non-2xx statuses return `Http`.
- Run `cargo deny --locked check licenses bans sources`. If it rejects `ISC` (ring) or `CDLA-Permissive-2.0` (webpki-roots), add exactly those to `deny.toml` `allow` with a comment naming the crate. Add nothing else.
- Worker (`worker::run(client, config, pool, rx)`), as a `tokio::select!` loop:
  - **On a nudge:** sleep 10 s, then `enrich_pending`.
  - **On a 15-minute interval (first tick immediate):**
    - `enrich_pending`, which pages through `pending_arena_games(pool, 100)` with 1 s between fetches. `GET /api/games/{id}`, then `parse_game(json, you_id, our_name)`, then `upsert_arena_game`. `our_name` is the engine's Arena snake name, learned from `EntryGames.our_name` during `refresh_ratings` and kept in memory. It only matters for legacy rows with no `you_id`, and is `None` until learned or for unmapped engines. To give legacy rows the name, run `refresh_ratings` before `enrich_pending` on each tick. `NotFound` calls `mark_arena_game_missing`. `Http` logs a warning and leaves the game for the next sweep.
    - `refresh_ratings` for each `(engine, snake)` in `config.snakes`. Call `GET /api/leaderboards` and `upsert_leaderboards`, then for each leaderboard `GET …/entries/{snake}/ratings`. `NotFound` means the snake has no entry there, so skip it. Then `upsert_ratings`, then `GET …/entries/{snake}/games?status=finished&limit=50`, `parse_entry_games`, `set_arena_placements(…, &entry.placements)`, and remember `entry.our_name`. Cache the set of leaderboards with an entry for 6 hours.
  - Nothing panics; errors are logged with `log::warn!`, never including the token.
- `main.rs`:
  - Build `ArenaConfig::from_env(&engines.names())`. On `Err` log and exit with a non-zero status, matching the engine-name validation behaviour.
  - On `Some`, `arena::start(…)` and register `Data<Option<ArenaQueue>>`. On `None`, register `Data::new(None::<ArenaQueue>)`.
- `handle_end`: add an `arena: Data<Option<ArenaQueue>>` extractor. After logging the outcome, if the tracked `source == GameSource::OfficialArena`, call `nudge(name, &game_state.game.id)`.

- [ ] **Step 1: Write failing tests** in `client.rs`. Each spins up a local actix `HttpServer` bound to `127.0.0.1:0` as a fake Arena:

```rust
#[actix_web::test] async fn sends_token_and_user_agent() {
    // fake route echoes request headers as JSON; assert authorization == "Bearer tok" and user-agent contains "FusionStreak"
}
#[actix_web::test] async fn not_found_maps_to_not_found() { /* 404 route → Err(ArenaError::NotFound) */ }
#[actix_web::test] async fn retries_after_429() {
    // route returns 429 with Retry-After: 0 the first time, then 200 {"ok":true}; assert Ok and two hits
}
```

- [ ] **Step 2:** Run `cargo test arena::client` and confirm it fails.
- [ ] **Step 3:** Implement the client, then the worker, `ArenaQueue`, `start` and the wiring.
- [ ] **Step 4:** Run the full test suite, clippy and `cargo deny --locked check licenses bans sources`, and confirm all pass. Also run `cargo machete`.
- [ ] **Step 5: Smoke test with the feature off.** Run the server without `ARENA_API_TOKEN` (see AGENTS.md); `/start`, `/move` and `/end` behave as before. Then run with `ARENA_API_TOKEN=x ARENA_SNAKES=bogus=1` and confirm startup fails with a clear message that does not include the token.
- [ ] **Step 6:** Commit: `feat(arena): fetch Arena game facts and ratings in the background`.

---

### Task 6: Stats API

**Files:** Modify `src/db.rs`, `src/responses.rs`, `src/main.rs`

**Interfaces:**
- Consumes: the tables from Task 2.
- Produces:
  - `StatsHistoryRecord` and `responses::OutcomeRecord` gain `placement: Option<i64>`, `death_turn: Option<i64>`, `death_cause: Option<String>`, `rating_after: Option<f64>` and `rating_delta: Option<f64>`.
  - `ParamsComparisonRow` gains `avg_placement: Option<f64>` and `avg_rating_delta: Option<f64>`.
  - `OutcomeFilter` gains `params_hash: Option<&'a str>`, used only by `/stats/deaths`. The other queries ignore it, so add it as an extra `AND (?n IS NULL OR params_hash = ?n)` everywhere for consistency.
  - `GET /stats/deaths` with query `engine, source, game_type, players, params_hash` returns `DeathStats { games: i64, survived: i64, causes: Vec<DeathCauseCount { cause: String, count: i64 }>, turn_buckets: Vec<TurnBucket { start: i64, count: i64 }> }`. Buckets are 25 turns wide (`start` = `death_turn / 25 * 25`), and `games` counts only rows with `arena_games.status = 'complete'`.
  - `GET /stats/rating` with query `engine, source, game_type, players` returns `RatingSeriesResponse { series: Vec<RatingSeries { leaderboard_id: String, name: String, game_type: GameType, players: i64, points: Vec<RatingPointRecord { at: String /* RFC 3339 */, season_id: String, rating: f64, smoothed: f64, delta: Option<f64>, game_id: Option<String>, params_hash: Option<String> }> }> }`.
    - Series are filtered by `arena_leaderboards.game_type` / `match_size` when `game_type` / `players` are given.
    - If `source` is given and isn't `official_arena`, the response has empty `series`.
- Shared SQL: one CTE, reused by history, params and rating, defined as a `const RATED: &str`:

```sql
rated AS (
  SELECT r.*, r.display_score - LAG(r.display_score) OVER (
           PARTITION BY r.engine, r.leaderboard_id, r.season_id ORDER BY r.created_at_us) AS delta
  FROM arena_ratings r)
```

  It joins as `outcomes o LEFT JOIN arena_games ag ON ag.engine = o.engine AND ag.game_id = o.game_id LEFT JOIN rated ON rated.engine = o.engine AND rated.created_at_us = ag.created_at_us`. Compose the query with `concat!` so sqlx still sees a literal.

- [ ] **Step 1: Write failing tests** in `db.rs`:

```rust
#[actix_web::test] async fn history_includes_arena_facts() { /* outcome + arena_games(placement 2, death 364) + rating point → fields set */ }
#[actix_web::test] async fn rating_delta_resets_per_season() {
    // points s1: 50@t1, 52@t2; s2: 40@t3 → deltas [None, Some(2.0), None]
}
#[actix_web::test] async fn params_comparison_averages_placement() { /* two games placements 1 and 3 → avg_placement 2.0 */ }
#[actix_web::test] async fn deaths_counts_causes_and_buckets() {
    // deaths: self-collision@364, self-collision@30, head-collision@40, survived → games 4, survived 1,
    // causes [self-collision 2, head-collision 1], buckets [{0,1},{25,1},{350,1}]
}
#[actix_web::test] async fn rating_series_filtered_by_players() {
    // two leaderboards (standard/4, standard/2) with points; players=2 → one series named Duels
}
#[actix_web::test] async fn rating_series_empty_for_non_arena_source() {}
```

- [ ] **Step 2:** Run the tests and confirm they fail.
- [ ] **Step 3: Implement** the queries, the response types and the handlers (`handle_stats_deaths`, `handle_stats_rating`), and register the routes `/stats/deaths` and `/stats/rating` plus their `ApiDoc` entries.
- [ ] **Step 4:** Run the tests, then hit `/api-doc/openapi.json` and confirm both endpoints appear.
- [ ] **Step 5:** Commit: `feat(stats): expose Arena placement, deaths and rating`.

---

### Task 7: Dashboard: tables and query plumbing

**Files:** Modify `dashboard/src/lib/types.ts`, `dashboard/src/components/RecentGames.svelte`, `dashboard/src/components/ParamsComparison.svelte`

**Interfaces:**
- Consumes: the Task 6 response shapes.
- Produces: TS types `DeathStats`, `RatingSeriesResponse`, `RatingSeries` and `RatingPointRecord` mirroring `responses.rs`, plus the new nullable fields on `StatsHistoryRecord` and `ParamsComparisonRow`.

- [ ] **Step 1: Update the types.**
- [ ] **Step 2: Recent games table.** Add columns:
  - **Place:** `placement ?? '-'`.
  - **Death:** `death_cause` and turn as `self-collision @364`, or `survived` when `placement === 1 && death_turn === null`, or `-`.
  - **Rating Δ:** signed, 1 decimal, or `-`.
- [ ] **Step 3: Params comparison table.** Add **Avg place** (1 decimal) and **Avg rating Δ** (signed, 2 decimals), each `-` when null.
- [ ] **Step 4:** Run `pnpm check && pnpm test && pnpm build` and confirm they pass.
- [ ] **Step 5:** Commit: `feat(dashboard): show placement, death and rating change per game`.

---

### Task 8: Dashboard: rating chart and deaths panel

**Files:**
- Create: `dashboard/src/lib/rating.ts`, `dashboard/src/lib/rating.test.ts`, `dashboard/src/components/RatingChart.svelte`, `dashboard/src/components/DeathsPanel.svelte`
- Modify: `dashboard/src/routes/Overview.svelte`, `dashboard/src/lib/query.ts`

**Interfaces:**
- Consumes: the Task 7 types and `buildQuery`. `buildQuery` gains no new filter; `params_hash` isn't exposed in the UI.
- Produces:

```ts
/** Split one series' points into chart segments at season boundaries. */
export function seasonSegments(points: RatingPointRecord[]): RatingPointRecord[][]
/** Indices where params_hash differs from the previous known (non-null) hash. */
export function paramsChanges(points: RatingPointRecord[]): number[]
```

- [ ] **Step 1: Write failing tests** in `rating.test.ts`:

```ts
test('splits at season change', () => {
  expect(seasonSegments([p('s1'), p('s1'), p('s2')]).map((s) => s.length)).toEqual([2, 1])
})
test('params changes skip nulls', () => {
  expect(paramsChanges([h('a'), h(null), h('a'), h('b')])).toEqual([3])
})
```

- [ ] **Step 2:** Run `pnpm test` and confirm it fails.
- [ ] **Step 3: Implement `rating.ts`**, then the components:
  - **`RatingChart.svelte`:** layerchart `LineChart`, following `WinRateChart.svelte`'s structure and styling. One line per series and segment. Vertical markers at `paramsChanges`. Tooltip shows the rating, Δ and a short params hash. With no series, show "No Arena rating data for these filters".
  - **`DeathsPanel.svelte`:** a cause breakdown (bar list or bar chart) and a death-turn histogram from `turn_buckets`, plus the survived count.
  - **`Overview.svelte`:** add `/stats/rating` and `/stats/deaths` to the existing `Promise.all` poll, using `buildQuery(e, { ...f, mergeVersions: false })`. Place `RatingChart` beside or under `WinRateChart`, and `DeathsPanel` near `RecentGames`.
- [ ] **Step 4:** Run `pnpm check && pnpm test && pnpm build` and confirm they pass.
- [ ] **Step 5:** Commit: `feat(dashboard): add Arena rating chart and deaths panel`.

---

### Task 9: Docs and live verification

**Files:** Modify `README.md`, `AGENTS.md`, `dashboard/README.md`

- [ ] **Step 1: README.** Add `ARENA_API_TOKEN` and `ARENA_SNAKES` to the env var table, with the token's permission: `games.read` is enough. Add `/stats/deaths` and `/stats/rating` to the routes table, and the new history and params fields.
- [ ] **Step 2: AGENTS.md.** Add a layout row for `src/arena/`. Add an architecture rule: "Arena API calls only from `src/arena/`, always with the token and the `FusionStreak` User-Agent, never on the move path; store only facts about our own snake."
- [ ] **Step 3: dashboard README.** Mention the new panels.
- [ ] **Step 4:** Run `typos` and the full command list in AGENTS.md (including `cargo deny`, `cargo machete`, `cargo doc`, and the dashboard job). Confirm all pass.
- [ ] **Step 5: Live check.** This needs the user's token, so ask the user to run it, or run it with a token they provide. Start with throwaway state plus `ARENA_API_TOKEN` and `ARENA_SNAKES=standard=52bbc1d4-c9b2-47c8-8952-7e05339bbf9b`, then:
  - Insert one `official_arena` outcome for game `028525b1-0952-496b-a771-853415a32950` with `you_id = 'd72a234f-4584-40b6-bdbe-e430962ae871'`.
  - After the first tick, `/stats/history` shows `placement 2, death_turn 364, death_cause self-collision`.
  - `/stats/rating?players=4` returns a `Standard 11x11` series with points.
- [ ] **Step 6:** Commit: `docs: document Arena enrichment`.
