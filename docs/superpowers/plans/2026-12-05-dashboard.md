# Dashboard Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A Svelte dashboard, embedded in and served by `fusion-snake`, showing server status, active games, and results per params set, plus a key-protected params editor with params history.

**Architecture:** New JSON endpoints in `src/` (status, active games, params comparison, params history) feed a Vite + Svelte 5 SPA under `dashboard/`. `build.rs` builds the SPA into `OUT_DIR`, `rust-embed` bundles it, and a handler serves it at `/dashboard/` with its own CSP. Games are credited to the params hash captured at `/start`.

**Tech Stack:** Rust 2024, Actix Web 4, sqlx 0.9 (SQLite), utoipa 6, rust-embed; Vite, Svelte 5 (runes), TypeScript, Tailwind v4, shadcn-svelte (Bits UI, chart via LayerChart), Vitest, pnpm.

**Spec:** `docs/superpowers/specs/2026-12-05-dashboard-design.md`

## Global Constraints

- All `AGENTS.md` commands must pass: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`, `RUSTFLAGS="-D warnings" cargo test --workspace --all-features --locked`, `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps --locked`, `cargo deny --locked check licenses bans sources`, `typos`, `cargo machete`. Run Rust commands with `SKIP_DASHBOARD_BUILD=1` until Task 6 lands, and whenever pnpm isn't wanted.
- **shadcn-svelte CLI commands (`init`, adding AI skills, `add <component>`) are run by the user, never by the agent.** At each "USER CHECKPOINT", print the exact command, stop, and wait for the user to confirm it ran.
- `clippy::pedantic` workspace-wide; no unexplained `#[allow]`. Conversions via `From`/`TryFrom`/`.cast_signed()`/`.cast_unsigned()`.
- Schema changes only in `db::run_migrations()`, idempotent, data-preserving. SQL must be string literals with bound parameters.
- Every new endpoint: `#[utoipa::path]`, entry in `ApiDoc.paths`, response structs with `ToSchema` in `responses.rs` listed in `ApiDoc.components`.
- No I/O on the move path. DB writes from request handlers go through `TrainingLogger` (fire-and-forget).
- Params hash text format is `format!("{hash:016x}")` everywhere (matches existing `outcomes.params_hash`).
- Arena game link: `https://arena.battlesnake.com/games/{GAME_ID}`, only for source `official_arena`.
- Overview defaults: source filter `official_arena`; low-sample threshold `20` games; poll status/active games every `5 s`, everything else every `60 s`; pause polling while `document.hidden`.
- API key: stored in `sessionStorage` under `fusion-snake.api-key`, sent as `X-API-Key`; any 401 clears it and re-prompts.
- Dashboard CSP (only for paths starting `/dashboard`): `default-src 'self'; img-src 'self' data:; style-src 'self' 'unsafe-inline'; script-src 'self'; connect-src 'self'; frame-ancestors 'none'`. Every other path keeps `default-src 'none'`. (`'unsafe-inline'` for styles only, because Bits UI/LayerChart set inline `style` attributes; tighten if the built bundle doesn't need it.)
- Conventional Commits; every commit ends with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Review Focus

1. **No `API_KEY` set (dev mode):** the dashboard must show an "auth disabled" warning and let admin actions through without asking for a key. Pinned in Task 4 (`status_reports_auth_disabled`) and Task 7 (`api_client_sends_no_key_when_none_stored`).
2. **Fresh or empty database:** every new endpoint returns empty lists or zeros (never a 500), and every panel has an empty state. Pinned in Task 3 (`comparison_on_empty_db_is_empty`) and Task 2 (`history_for_unknown_engine_is_empty`).
3. **Legacy rows with NULL `params_hash`/`engine_version`:** these group into an "unknown" row rather than being dropped. Pinned in Task 3 (`comparison_groups_null_hash_as_unknown`).
4. **Params saved mid-game, or a game ending after a server restart:** a running game keeps its start hash, and an untracked game falls back to the current hash. Pinned in Task 1.
5. **Requests under `/dashboard`:** `/dashboard` and `/dashboard/` serve `index.html`, a missing asset gets a 404 (not `index.html`), and the dashboard CSP never leaks onto API routes. Pinned in Task 6.

---

## File Structure

**Rust (modify unless noted)**
- `src/stats.rs`: `ActiveGame.params_hash`, `outcome_params_hash()`
- `src/engine_routes.rs`: capture hash at start, use it at end, record params sets on set/reset, mount `/config/history`
- `src/db.rs`: `params_sets` table, `format_params_hash`, `insert_params_set`, `get_params_sets`, `OutcomeFilter`, `get_params_comparison`, filters on `get_stats_history`
- `src/training.rs`: `log_params_set`
- `src/responses.rs`: new response structs, two new fields on `StatsHistoryRecord`
- `src/auth.rs`: `is_enabled()`
- `src/engine_registry.rs`: reserve `dashboard` and `status`; `statuses()`, `record_params_sets()`
- `src/status.rs` (create): `/status`, `/status/active-games` handlers, `ServerStart`
- `src/dashboard.rs` (create): embedded assets, `/dashboard` handler, `csp_for_path`
- `src/main.rs`: wiring, CSP per path, query structs, `ApiDoc`
- `build.rs` (create): build, copy or placeholder the SPA into `$OUT_DIR/dashboard`
- `Cargo.toml`: `rust-embed`, `build = "build.rs"`

**Frontend (all created under `dashboard/`)**
- `package.json`, `pnpm-lock.yaml`, `vite.config.ts`, `svelte.config.js`, `tsconfig.json`, `index.html`, `README.md`
- `src/main.ts`, `src/App.svelte` (hash router), `src/app.css`
- `src/lib/types.ts`: TS mirrors of the response structs
- `src/lib/api.ts`: fetch wrapper, key storage, 401 handling
- `src/lib/auth.svelte.ts`: reactive key and unlock-dialog state
- `src/lib/poll.svelte.ts`: visibility-aware polling
- `src/lib/format.ts`: `arenaLink`, `shortHash`, `timeAgo`, `isLowSample`, `winRate`
- `src/lib/params-schema.ts`: OpenAPI schema → field tree
- `src/lib/params-diff.ts`: flatten and diff two params objects
- `src/routes/Overview.svelte`, `src/routes/Params.svelte`
- `src/components/`: `StatusBar`, `Filters`, `ActiveGames`, `ParamsComparison`, `WinRateChart`, `RecentGames`, `UnlockDialog`, `ParamsForm`, `ParamsHistory`
- `src/components/ui/`: generated by shadcn-svelte (user-run)

**Build/CI/docs:** `.github/workflows/{ci,benchmarks,rust-canary,fusionsnake,release-docker}.yml`, `src/Dockerfile`, `.gitignore`, `_typos.toml`, `README.md`, `AGENTS.md`

---

### Task 1: Credit games to the params they started with

**Files:**
- Modify: `src/stats.rs` (`ActiveGame`, new fn, tests)
- Modify: `src/engine_routes.rs` (`handle_start`, `handle_end`; make `params_hash` `pub(crate)`)

**Interfaces:**
- Produces: `ActiveGame { …, pub params_hash: Option<u64> }`; `pub fn outcome_params_hash(tracked: Option<&ActiveGame>, current: Option<u64>) -> Option<u64>` in `src/stats.rs`; `pub(crate) fn params_hash<P: Serialize>(params: &P) -> Option<u64>` in `engine_routes.rs`.

- [ ] **Step 1: Write failing tests in `src/stats.rs` `mod tests`**

Add `params_hash: Some(1)` to the existing `game()` test helper. Then:

```rust
#[test]
fn outcome_uses_hash_captured_at_start() {
    let tracked = game(time::OffsetDateTime::now_utc()); // params_hash: Some(1)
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
```

- [ ] **Step 2: Run** `SKIP_DASHBOARD_BUILD=1 cargo test -p fusion-snake outcome_` and expect a compile failure (`outcome_params_hash` not found).
- [ ] **Step 3: Implement.** Add the field and `outcome_params_hash` (`tracked.and_then(|g| g.params_hash).or(current)`). In `handle_start`, set `params_hash: params_hash(&engine.get_params().await)`. In `handle_end`, compute `outcome_params_hash(tracked.as_ref(), params_hash(&engine.get_params().await))` before `tracked` is destructured, and pass that to `attributed_to`. Update the module doc in `stats.rs` to mention params attribution.
- [ ] **Step 4: Run** `SKIP_DASHBOARD_BUILD=1 cargo test -p fusion-snake` and expect a PASS.
- [ ] **Step 5: Commit** `fix: credit each game to the params it started with`

---

### Task 2: Params history storage and endpoint

**Files:**
- Modify: `src/db.rs`, `src/training.rs`, `src/responses.rs`, `src/engine_routes.rs`, `src/engine_registry.rs`, `src/main.rs`

**Interfaces:**
- Consumes: `params_hash` (Task 1).
- Produces:
  - `pub fn format_params_hash(hash: u64) -> String` (db.rs). `insert_outcome` switches to using it.
  - `pub async fn insert_params_set(pool: &SqlitePool, engine: &str, params_hash: &str, params_json: &str)`. It runs `INSERT OR IGNORE` with `first_seen = format_timestamp(now)` and logs errors without returning them.
  - `pub async fn get_params_sets(pool: &SqlitePool, engine: &str) -> Result<responses::ParamsHistoryResponse, String>`, ordered by `first_seen DESC`.
  - `TrainingLogger::log_params_set(&self, engine: &'static str, params_hash: u64, params_json: String)`, fire-and-forget.
  - `EngineRegistry::record_params_sets(&self, pool: &SqlitePool)` (async), awaited once in `main` after `prime()`.
  - `responses::ParamsSetRecord { params_hash: String, #[schema(value_type = Object)] params: serde_json::Value, first_seen: String }`
  - `responses::ParamsHistoryResponse { data: Vec<ParamsSetRecord>, count: usize }`
  - Route `GET /{engine}/config/history` → `handle_config_history<E>`, inside the existing key-protected `/config` scope.

- [ ] **Step 1: Write failing tests in `src/db.rs` `mod tests`**

```rust
#[actix_web::test]
async fn params_sets_record_first_sighting_once() {
    let pool = memory_pool().await;
    run_migrations(&pool).await;
    insert_params_set(&pool, "standard", "00000000000000aa", r#"{"w":1}"#).await;
    insert_params_set(&pool, "standard", "00000000000000aa", r#"{"w":1}"#).await;
    insert_params_set(&pool, "standard", "00000000000000bb", r#"{"w":2}"#).await;
    let history = get_params_sets(&pool, "standard").await.unwrap();
    assert_eq!(history.count, 2);
    assert_eq!(history.data[0].params_hash, "00000000000000bb"); // newest first
    assert_eq!(history.data[1].params, serde_json::json!({"w": 1}));
}

#[actix_web::test]
async fn history_for_unknown_engine_is_empty() {
    let pool = memory_pool().await;
    run_migrations(&pool).await;
    assert_eq!(get_params_sets(&pool, "nope").await.unwrap().count, 0);
}

#[test]
fn params_hash_is_zero_padded_hex() {
    assert_eq!(format_params_hash(0xabc), "0000000000000abc");
}

#[actix_web::test]
async fn params_sets_migration_is_idempotent() {
    let pool = memory_pool().await;
    run_migrations(&pool).await;
    run_migrations(&pool).await;
}
```

- [ ] **Step 2: Run** `SKIP_DASHBOARD_BUILD=1 cargo test -p fusion-snake params_` and expect a compile failure.
- [ ] **Step 3: Implement storage.** Add a `CREATE TABLE IF NOT EXISTS params_sets (engine TEXT NOT NULL, params_hash TEXT NOT NULL, params TEXT NOT NULL, first_seen TEXT NOT NULL, PRIMARY KEY (engine, params_hash))` constant, executed from a new `create_params_sets_table` called at the end of `run_migrations`. Then add `format_params_hash`, `insert_params_set`, `get_params_sets` (parse `params` with `serde_json::from_str`, falling back to `Value::Null` on error) and `log_params_set`.
- [ ] **Step 4: Run** `SKIP_DASHBOARD_BUILD=1 cargo test -p fusion-snake params_` and expect a PASS.
- [ ] **Step 5: Wire recording and the endpoint.**
  - `handle_set_config` and `handle_reset_config` take `training: Data<TrainingLogger>`. On success they read `engine.get_params().await`, compute the hash, and call `log_params_set` with `serde_json::to_string(&params)`.
  - `record_params_sets` does the same for each engine, awaiting `db::insert_params_set` directly. This happens at startup, not on the move path.
  - Add `handle_config_history<E>`, with `#[utoipa::path(get, path = "/{engine}/config/history", tag = "Config", security(("api_key" = [])), …)]`. It needs a 200 `ParamsHistoryResponse`, a 401, and a 500 `ErrorResponse`. Add it to `ApiDoc` and the new schemas to `components`.
  - Update the route table in the `engine_routes.rs` module doc.
- [ ] **Step 6: Smoke test.** Run `DATABASE_URL=sqlite:/tmp/fs/t.db STANDARD_ENGINE_PARAMS_FILE=/tmp/fs/p.json SKIP_DASHBOARD_BUILD=1 cargo run`, then `curl -s 127.0.0.1:6666/standard/config/history`. Expect one entry whose `params` equals `GET /standard/config`.
- [ ] **Step 7: Commit** `feat: record params history and expose /<engine>/config/history`

---

### Task 3: Params comparison and filtered history

**Files:**
- Modify: `src/db.rs`, `src/responses.rs`, `src/main.rs`

**Interfaces:**
- Produces:
  - `pub struct OutcomeFilter<'a> { pub engine: Option<&'a str>, pub source: Option<&'a str>, pub game_type: Option<&'a str> }` (db.rs, `Default`)
  - `pub async fn get_params_comparison(pool: &SqlitePool, filter: &OutcomeFilter<'_>, merge_versions: bool) -> Result<responses::ParamsComparisonResponse, String>`
  - `get_stats_history(pool, filter: &OutcomeFilter<'_>, limit)`. The existing `engine` param becomes the filter, and the window totals are computed over filtered rows only.
  - `responses::ParamsComparisonRow { engine: String, params_hash: Option<String>, engine_version: Option<String>, games: i64, wins: i64, losses: i64, draws: i64, win_rate: f64, avg_turns: f64, avg_max_length: f64, first_played: String, last_played: String }`. `win_rate` is a percentage from 0 to 100. `engine_version` is `None` when merged.
  - `responses::ParamsComparisonResponse { data: Vec<ParamsComparisonRow>, count: usize }`, ordered by `last_played DESC`.
  - `StatsHistoryRecord` gains `params_hash: Option<String>` and `engine_version: Option<String>`. This makes `/stats/history` serve the recent-games list, so no `/stats/recent` endpoint is added.
  - `GET /stats/params?engine=&source=&game_type=&merge_versions=` with `ParamsQuery { engine: Option<String>, source: Option<GameSource>, game_type: Option<GameType>, merge_versions: Option<bool> }`. Invalid enum values return 400 via serde.
  - `HistoryQuery` gains `source: Option<GameSource>` and `game_type: Option<GameType>`.

- [ ] **Step 1: Write failing tests in `src/db.rs`.** Add a helper `seed(pool, engine, game_id, won, source, game_type, hash: Option<u64>, version)` that uses `insert_outcome`.

```rust
#[actix_web::test]
async fn comparison_on_empty_db_is_empty() {
    let pool = memory_pool().await; run_migrations(&pool).await;
    let rows = get_params_comparison(&pool, &OutcomeFilter::default(), false).await.unwrap();
    assert_eq!(rows.count, 0);
}

#[actix_web::test]
async fn comparison_splits_by_version_unless_merged() {
    // hash 0xa: 2 games on "1.0.0" (1 win), 1 game on "1.1.0" (win); all official_arena
    let split = get_params_comparison(&pool, &OutcomeFilter::default(), false).await.unwrap();
    assert_eq!(split.count, 2);
    let merged = get_params_comparison(&pool, &OutcomeFilter::default(), true).await.unwrap();
    assert_eq!(merged.count, 1);
    assert_eq!(merged.data[0].games, 3);
    assert_eq!(merged.data[0].wins, 2);
    assert!((merged.data[0].win_rate - 66.666).abs() < 0.01);
    assert_eq!(merged.data[0].engine_version, None);
}

#[actix_web::test]
async fn comparison_filters_by_source_and_game_type() {
    // one official_arena/duel game, one custom/standard game, same hash
    let f = OutcomeFilter { source: Some("official_arena"), ..Default::default() };
    assert_eq!(get_params_comparison(&pool, &f, true).await.unwrap().data[0].games, 1);
    let f = OutcomeFilter { game_type: Some("standard"), ..Default::default() };
    assert_eq!(get_params_comparison(&pool, &f, true).await.unwrap().data[0].games, 1);
}

#[actix_web::test]
async fn comparison_groups_null_hash_as_unknown() {
    // two games with hash None
    let rows = get_params_comparison(&pool, &OutcomeFilter::default(), true).await.unwrap();
    assert_eq!(rows.count, 1);
    assert_eq!(rows.data[0].params_hash, None);
    assert_eq!(rows.data[0].games, 2);
}

#[actix_web::test]
async fn history_cumulative_counts_only_filtered_rows() {
    // 2 custom games then 1 official_arena game
    let f = OutcomeFilter { source: Some("official_arena"), ..Default::default() };
    let h = get_stats_history(&pool, &f, 100).await.unwrap();
    assert_eq!(h.count, 1);
    assert_eq!(h.data[0].cumulative_games, 1);
    assert_eq!(h.data[0].params_hash.as_deref(), Some("000000000000000a"));
}
```

- [ ] **Step 2: Run** `SKIP_DASHBOARD_BUILD=1 cargo test -p fusion-snake comparison_ history_` and expect a compile failure.
- [ ] **Step 3: Implement `get_params_comparison`.** Use one literal query with the binds `?1 engine`, `?2 source`, `?3 game_type`, `?4 merge_versions`. The `WHERE` uses the existing `?n IS NULL OR col = ?n` pattern.

```sql
SELECT engine, params_hash,
       CASE WHEN ?4 THEN NULL ELSE engine_version END AS version_key,
       COUNT(*) AS games, SUM(won) AS wins,
       SUM(CASE WHEN won = 0 AND is_draw = 0 THEN 1 ELSE 0 END) AS losses,
       SUM(is_draw) AS draws, AVG(total_turns) AS avg_turns,
       AVG(max_length_reached) AS avg_max_length,
       MIN(recorded_at) AS first_played, MAX(recorded_at) AS last_played
FROM outcomes WHERE …
GROUP BY engine, params_hash, version_key
ORDER BY last_played DESC
```

  Then extend `get_stats_history` (same `WHERE` plus the two new columns) and update its caller in `main.rs`.
- [ ] **Step 4: Run** `SKIP_DASHBOARD_BUILD=1 cargo test -p fusion-snake` and expect a PASS.
- [ ] **Step 5: Add `handle_params_comparison`** at `/stats/params` (public, tag `Stats`, `params(ParamsQuery)`) plus the `ApiDoc` entries. Smoke test with `curl '127.0.0.1:6666/stats/params?source=official_arena'`, which should return 200 `{"data":[],"count":0}` on an empty DB. Expect `?source=bogus` to return 400.
- [ ] **Step 6: Commit** `feat: add /stats/params comparison and filters on /stats/history`

---

### Task 4: Status and active-games endpoints

**Files:**
- Create: `src/status.rs`
- Modify: `src/auth.rs`, `src/engine_registry.rs`, `src/responses.rs`, `src/main.rs`

**Interfaces:**
- Consumes: `ActiveGame.params_hash` (Task 1), `db::format_params_hash` (Task 2).
- Produces:
  - `pub fn is_enabled() -> bool` in `auth.rs` (`API_KEY` set and non-empty). `validate_api_key` uses it.
  - `pub struct ServerStart(pub time::OffsetDateTime)`, registered as `Data` in `main`.
  - `EngineRegistry::statuses(&self) -> impl Future<Output = Vec<(&'static str, Option<u64>)>>`, giving the current params hash per engine.
  - `responses::StatusResponse { version: &'static str, started_at: String, uptime_seconds: i64, auth_enabled: bool, engines: Vec<EngineStatus> }`
  - `responses::EngineStatus { name: String, params_hash: Option<String>, active_games: usize }`
  - `responses::ActiveGameRecord { engine: String, game_id: String, source: GameSource, game_type: GameType, last_turn: u32, started_at: String, params_hash: Option<String> }`
  - `responses::ActiveGamesResponse { data: Vec<ActiveGameRecord>, count: usize }`, sorted by `started_at` descending.
  - `pub fn build_status(...) -> StatusResponse` and `pub fn snapshot_active_games(games: &ActiveGames, engine: Option<&str>) -> ActiveGamesResponse` in `status.rs`. These are pure enough to unit-test. `snapshot_active_games` clones the entries under the lock, releases it, then maps them.
  - Routes: `GET /status` and `GET /status/active-games?engine=`, both public.
  - `RESERVED_NAMES` becomes `["stats", "training", "api-doc", "status", "dashboard"]`.

- [ ] **Step 1: Write failing tests in `src/status.rs`**

```rust
#[test]
fn status_reports_auth_disabled() {
    let s = build_status(start, now, false, &[("standard", Some(0xa))], &active);
    assert!(!s.auth_enabled);
    assert_eq!(s.engines[0].params_hash.as_deref(), Some("000000000000000a"));
}

#[test]
fn status_counts_active_games_per_engine() { /* 2 standard games → engines[0].active_games == 2 */ }

#[test]
fn snapshot_filters_by_engine_and_sorts_newest_first() { /* ... */ }

#[test]
fn snapshot_of_empty_tracker_is_empty() {
    assert_eq!(snapshot_active_games(&create_active_games(), None).count, 0);
}
```

  Also add `rejects_dashboard_name` in `engine_registry.rs`: `validate_names(&["dashboard"])` should panic with "reserved".
- [ ] **Step 2: Run** `SKIP_DASHBOARD_BUILD=1 cargo test -p fusion-snake status_ snapshot_ rejects_dashboard` and expect a FAIL.
- [ ] **Step 3: Implement** `status.rs`, `auth::is_enabled`, `EngineRegistry::statuses`, and the reserved names. Add handlers with `#[utoipa::path]` under tag `Status`, register them in `ApiDoc`, and mount them in `main.rs`.
- [ ] **Step 4: Run** `SKIP_DASHBOARD_BUILD=1 cargo test -p fusion-snake` and expect a PASS. For the smoke test, `curl 127.0.0.1:6666/status` should show `auth_enabled: false` and the `standard` engine. POST a `GameState` to `/standard/start`, then `curl /status/active-games` should list that game.
- [ ] **Step 5: Commit** `feat: add /status and /status/active-games`

---

### Task 5: Frontend scaffold and API client

**Files:**
- Create: everything under `dashboard/` except `src/routes`, `src/components` and `src/components/ui`
- Modify: `.gitignore` (add `/dashboard/node_modules`, `/dashboard/dist`), `_typos.toml` (exclude `dashboard/pnpm-lock.yaml`)

**Interfaces:**
- Consumes: the JSON shapes from Tasks 2–4.
- Produces (TypeScript):
  - `types.ts`: `StatusResponse`, `EngineStatus`, `ActiveGameRecord`, `ParamsComparisonRow`, `StatsHistoryRecord`, `ParamsSetRecord`, with field names exactly matching the Rust structs (snake_case).
  - `api.ts`: `class UnauthorizedError extends Error`; `getKey(): string | null`; `setKey(k: string): void`; `clearKey(): void`; `apiGet<T>(path: string): Promise<T>`; `apiPost<T>(path: string, body?: unknown): Promise<T>`. Both functions send `X-API-Key` only if a key is stored. On a 401 they `clearKey()` and throw `UnauthorizedError`. On any other non-2xx response they throw `Error` with the body's `error` field.
  - `format.ts`: `LOW_SAMPLE_GAMES = 20`; `arenaLink(gameId: string, source: string): string | null`; `shortHash(h: string | null): string` (first 4 characters plus `…`, or `"unknown"`); `timeAgo(iso: string, now?: Date): string`; `isLowSample(games: number): boolean`.
  - `poll.svelte.ts`: `poll(fn: () => Promise<void>, intervalMs: number): () => void` runs immediately and then every interval. It skips while `document.hidden` and runs again on `visibilitychange` to visible. It returns a cleanup function.
  - `App.svelte`: hash router. `#/` or an empty hash shows `Overview`; `#/params/<engine>` shows `Params`.

- [ ] **Step 1: Scaffold.** Run `pnpm create vite@latest dashboard --template svelte-ts`. Add Tailwind v4 via `@tailwindcss/vite` and `@import "tailwindcss";` in `src/app.css`. Add the `$lib` → `src/lib` alias in `vite.config.ts` and `tsconfig.json`. Set Vite `base: '/dashboard/'` and `server.proxy` for `/status`, `/stats`, `/standard`, `/api-doc` → `http://127.0.0.1:6666`. Add `vitest` with the `jsdom` environment. Tests are plain TS unit tests, with no component-rendering library. Add scripts: `dev`, `build`, `check` (`svelte-check`), `test` (`vitest run`). Commit the lockfile.
- [ ] **Step 2: USER CHECKPOINT: shadcn-svelte init and AI skills.** Ask the user to run, from `dashboard/`:

  ```bash
  pnpm dlx shadcn-svelte@latest init
  ```

  Mention that they can also add any shadcn-svelte AI skills/MCP they want at this point. Wait for confirmation, then verify `components.json` exists and `pnpm build` passes.
- [ ] **Step 3: USER CHECKPOINT: components.** Ask the user to run:

  ```bash
  pnpm dlx shadcn-svelte@latest add button card table badge dialog alert-dialog alert input label switch select tooltip skeleton separator chart
  ```

  Wait for confirmation, then verify `src/lib/components/ui/` (or the path set in `components.json`) is populated and `pnpm check` passes.
- [ ] **Step 4: Write failing tests** `src/lib/format.test.ts` and `src/lib/api.test.ts`.

```ts
test('arena link only for arena games', () => {
  expect(arenaLink('abc', 'official_arena')).toBe('https://arena.battlesnake.com/games/abc');
  expect(arenaLink('abc', 'custom')).toBeNull();
});
test('low sample below 20', () => { expect(isLowSample(19)).toBe(true); expect(isLowSample(20)).toBe(false); });
test('shortHash', () => { expect(shortHash('a3f1009c00000000')).toBe('a3f1…'); expect(shortHash(null)).toBe('unknown'); });

test('api_client_sends_no_key_when_none_stored', async () => { /* mock fetch; assert no X-API-Key header */ });
test('api client sends stored key', async () => { setKey('k'); /* assert header X-API-Key: k */ });
test('401 clears key and throws UnauthorizedError', async () => { /* fetch → 401; expect rejects UnauthorizedError; getKey() === null */ });
```

- [ ] **Step 5: Run** `pnpm test` and expect a FAIL. Implement `format.ts`, `api.ts`, `auth.svelte.ts` and `poll.svelte.ts`, then run `pnpm test && pnpm check && pnpm build` and expect a PASS.
- [ ] **Step 6: Commit** `feat(dashboard): scaffold Svelte app and API client`

---

### Task 6: Embed and serve the dashboard

**Files:**
- Create: `build.rs`, `src/dashboard.rs`
- Modify: `Cargo.toml`, `src/main.rs` (`SecurityHeaders`, routes)

**Interfaces:**
- Consumes: `dashboard/` with a `pnpm build` script (Task 5).
- Produces:
  - `build.rs` writes the SPA to `$OUT_DIR/dashboard` and picks the first matching mode:
    1. `SKIP_DASHBOARD_BUILD` is set: write a placeholder `index.html` that says the dashboard wasn't built and explains how to build it.
    2. `DASHBOARD_DIST=<path>` is set: copy that prebuilt directory (used by Docker).
    3. Otherwise: run `pnpm install --frozen-lockfile`, then `pnpm build --outDir <OUT_DIR>/dashboard --emptyOutDir`, in `dashboard/`. If `pnpm` is missing, panic with a message naming `SKIP_DASHBOARD_BUILD`.

    It emits `cargo:rerun-if-env-changed` for both env vars, and `cargo:rerun-if-changed` for `dashboard/src`, `dashboard/index.html`, `dashboard/package.json`, `dashboard/pnpm-lock.yaml`, `dashboard/vite.config.ts` and `dashboard/components.json`.
  - `rust-embed` with features `interpolate-folder-path` and `mime-guess`, plus `#[derive(Embed)] #[folder = "$OUT_DIR/dashboard"] struct Assets;`. Use the current major version, and check that `cargo deny` licenses pass.
  - `pub fn csp_for_path(path: &str) -> &'static str` in `dashboard.rs`. It returns the dashboard CSP from Global Constraints when `path == "/dashboard" || path.starts_with("/dashboard/")`, and `"default-src 'none'"` otherwise. `SecurityHeaders` reads `req.path()` before calling the inner service and uses this function.
  - `pub fn configure(cfg: &mut web::ServiceConfig)` mounts `GET /dashboard` (308 redirect to `/dashboard/`), `GET /dashboard/` (`index.html`) and `GET /dashboard/{path:.*}`. A missing asset gets a 404. `index.html` gets `Cache-Control: no-cache`, and files under `assets/` get `public, max-age=31536000, immutable`.
  - The dashboard routes are excluded from OpenAPI. They aren't part of the API.

- [ ] **Step 1: Write failing tests in `src/dashboard.rs`** (using `actix_web::test::init_service` against `App::new().configure(configure)`)

```rust
#[test]
fn csp_is_relaxed_only_for_dashboard() {
    assert!(csp_for_path("/dashboard/").contains("script-src 'self'"));
    assert!(csp_for_path("/dashboard/assets/x.js").contains("script-src 'self'"));
    assert_eq!(csp_for_path("/dashboardx"), "default-src 'none'");
    assert_eq!(csp_for_path("/stats"), "default-src 'none'");
}

#[actix_web::test]
async fn index_served_with_no_cache() { /* GET /dashboard/ → 200, text/html, Cache-Control: no-cache */ }

#[actix_web::test]
async fn bare_path_redirects() { /* GET /dashboard → 308, Location: /dashboard/ */ }

#[actix_web::test]
async fn missing_asset_is_404() { /* GET /dashboard/assets/nope.js → 404 */ }
```

  These run against the placeholder under `SKIP_DASHBOARD_BUILD=1`, which is how CI runs them.
- [ ] **Step 2: Run** `SKIP_DASHBOARD_BUILD=1 cargo test -p fusion-snake dashboard` and expect a FAIL.
- [ ] **Step 3: Implement** `build.rs`, `dashboard.rs` and the `SecurityHeaders` change. Add `build = "build.rs"` to `[package]`.
- [ ] **Step 4: Run** `SKIP_DASHBOARD_BUILD=1 cargo test -p fusion-snake` and expect a PASS. Then run `cargo build` without the skip flag (this runs pnpm), start the server, and open `http://127.0.0.1:6666/dashboard/`. The Vite app should load with no CSP errors in the console. Check `curl -sI 127.0.0.1:6666/stats | grep -i content-security` and expect `default-src 'none'`.
- [ ] **Step 5: Commit** `feat: embed and serve the dashboard at /dashboard/`

---

### Task 7: Overview page

**Files:**
- Create: `dashboard/src/routes/Overview.svelte`, `dashboard/src/components/{StatusBar,Filters,ActiveGames,ParamsComparison,WinRateChart,RecentGames,UnlockDialog}.svelte`
- Modify: `dashboard/src/App.svelte` (header with engine selector, Overview and Params nav, "auth disabled" badge, unlock button)

**Interfaces:**
- Consumes: `apiGet`, `poll`, `format.ts`, `types.ts` (Task 5); `/status`, `/status/active-games`, `/stats/params`, `/stats/history` (Tasks 3–4).
- Produces: `Filters` state shape `{ source: 'official_arena' | 'official' | 'custom' | 'unknown' | 'all', gameType: 'all' | 'standard' | 'duel' | …, mergeVersions: boolean }`. `'all'` omits the query param. The selected engine comes from `App`, defaulting to the first in `/status.engines`.

- [ ] **Step 1: Write failing test** `src/lib/query.test.ts` for `buildQuery(engine: string, f: Filters, extra?: Record<string,string>): string` (in `src/lib/query.ts`). Example: `buildQuery('standard', {source:'official_arena', gameType:'all', mergeVersions:true})` → `?engine=standard&source=official_arena&merge_versions=true`. A filter set to `'all'` is omitted.
- [ ] **Step 2: Run** `pnpm test` (expect a FAIL), implement `query.ts`, and expect a PASS.
- [ ] **Step 3: Build the components** using the shadcn `Card`, `Table`, `Badge`, `Select`, `Switch` and `Chart`.
  - **StatusBar:** version, uptime, and the auth-disabled warning.
  - **ActiveGames:** game type, turn, `timeAgo(started_at)`, arena link. Empty state: "No games in progress".
  - **ParamsComparison:** columns per the spec, with the current row marked ★ (its hash equals `/status` `params_hash` for the engine, and its version equals `/status.version`, or it's merged). Rows where `isLowSample` is true are rendered with reduced opacity and a "low sample" tooltip. Each hash links to `#/params/<engine>?hash=<full>`.
  - **WinRateChart:** `cumulative_win_rate` over `recorded_at` from `/stats/history?limit=1000`, in chronological order.
  - **RecentGames:** first 20 rows of the same history response, showing W/L/D, game type, turns, `shortHash`, `timeAgo` and arena link.
  - **UnlockDialog:** a password input that calls `setKey` and closes.

  Polling: status and active games every 5 s, comparison and history every 60 s, all through `poll()`. Re-fetch immediately when the filters or engine change.
- [ ] **Step 4: Verify.** `pnpm test && pnpm check && pnpm build`. Then run the server (Task 6 build) against a DB that has outcomes. Real data works, or seed one with the Task 3 test helper approach via `sqlite3`. Check the following manually: filters change the table and chart, an empty DB shows empty states and no console errors, and an arena row's link opens `arena.battlesnake.com/games/…`.
- [ ] **Step 5: Commit** `feat(dashboard): overview with status, active games and params comparison`

---

### Task 8: Params page

**Files:**
- Create: `dashboard/src/lib/params-schema.ts`, `dashboard/src/lib/params-diff.ts` (+ tests), `dashboard/src/routes/Params.svelte`, `dashboard/src/components/{ParamsForm,ParamsHistory}.svelte`

**Interfaces:**
- Consumes: `/api-doc/openapi.json`, `GET`/`POST /<engine>/config`, `POST /<engine>/config/reset`, `GET /<engine>/config/history`, `/status/active-games?engine=`.
- Produces:
  - `type Field = { kind: 'number'; key: string; label: string; integer: boolean; description?: string } | { kind: 'boolean'; key; label; description? } | { kind: 'string'; key; label; description? } | { kind: 'object'; key; label; children: Field[] }`
  - `fieldsFromSchema(openapi: unknown, schemaName: string): Field[]` resolves `$ref: '#/components/schemas/X'` recursively. It treats `integer` vs `number` per the schema `type`, uses `description` for help text, and falls back to `kind: 'string'` with JSON editing for unsupported shapes. `paramsSchemaName(openapi: unknown, current: Record<string, unknown>): string | null` picks the schema in `components.schemas` whose property set equals the current params' top-level keys. For `standard`, that's `HeuristicParams`. The OpenAPI path documents the body only as `Object`, so this avoids any per-engine code.
  - `diffParams(prev: unknown, next: unknown): { path: string; before: unknown; after: unknown }[]` flattens nested objects to dotted paths and lists only changed leaves, sorted by path.

- [ ] **Step 1: Write failing tests**

```ts
test('resolves $ref and nested objects', () => {
  const api = { components: { schemas: {
    P: { type: 'object', properties: { a: { type: 'integer' }, n: { $ref: '#/components/schemas/N' } } },
    N: { type: 'object', properties: { b: { type: 'boolean' }, c: { type: 'number' } } } } } };
  expect(fieldsFromSchema(api, 'P')).toEqual([
    { kind: 'number', key: 'a', label: 'a', integer: true },
    { kind: 'object', key: 'n', label: 'n', children: [
      { kind: 'boolean', key: 'b', label: 'b' }, { kind: 'number', key: 'c', label: 'c', integer: false } ] } ]);
});
test('picks schema whose keys match current params', () => { /* paramsSchemaName */ });
test('diff lists changed leaves only', () => {
  expect(diffParams({ a: 1, n: { b: true } }, { a: 2, n: { b: true } }))
    .toEqual([{ path: 'a', before: 1, after: 2 }]);
});
test('diff against nothing lists all leaves as added', () => { /* prev = null → before: undefined */ });
```

- [ ] **Step 2: Run** `pnpm test` (expect a FAIL), implement both modules, and expect a PASS.
- [ ] **Step 3: Build the page.**
  - Fetching: if `getKey()` is null and auth is enabled (from `/status`), open `UnlockDialog` before fetching. `UnauthorizedError` re-opens the dialog.
  - **ParamsForm:** renders the `Field[]` (`Input type=number` with `step=1` for integers, `Switch` for booleans, nested `Card`s for objects) bound to a working copy. Save shows an `AlertDialog` listing `diffParams(current, working)`, with "N games in progress will keep their starting params" when `/status/active-games?engine=` is non-empty, and then calls `POST /<engine>/config`. Reset uses an `AlertDialog` and then `POST /<engine>/config/reset`. A 400 shows the server's `error` string in an `Alert` above the form.
  - **ParamsHistory:** list of `shortHash`, `first_seen` and "current" badge. Selecting an entry shows its values and `diffParams(previousEntry.params, entry.params)`. When opened via `?hash=` with no matching entry, show "Values not recorded for this params set (used before history tracking)".
- [ ] **Step 4: Verify.** `pnpm test && pnpm check && pnpm build`. With `API_KEY=secret`, the page prompts for a key. A wrong key re-prompts. With the right key, change one value and save: the history list gains an entry, its diff shows exactly that change, and `/status` reports the new hash. Sending an invalid value (e.g. negative weight, if `validate()` rejects it) shows the error message and leaves params unchanged. Without `API_KEY`, there's no prompt and the auth-disabled badge is visible.
- [ ] **Step 5: Commit** `feat(dashboard): params editor with history and diffs`

---

### Task 9: CI, Docker and docs

**Files:**
- Modify: `.github/workflows/ci.yml`, `benchmarks.yml`, `rust-canary.yml`, `fusionsnake.yml`, `release-docker.yml`, `src/Dockerfile`, `README.md`, `AGENTS.md`
- Create: `dashboard/README.md`

- [ ] **Step 1: CI.**
  - In `ci.yml`, add `SKIP_DASHBOARD_BUILD: "1"` to the top-level `env`. Read the other four workflows and do the same in any job that runs `cargo` but doesn't produce the release image.
  - Add a `dashboard` job: checkout, `pnpm/action-setup` (version from `packageManager` in `package.json`), `actions/setup-node` with `cache: pnpm` and `cache-dependency-path: dashboard/pnpm-lock.yaml`, then in `dashboard/` run `pnpm install --frozen-lockfile`, `pnpm check`, `pnpm test`, `pnpm build`.
  - Add `dashboard` to `ci-success.needs`.
- [ ] **Step 2: Dockerfile.** Add a first stage `FROM node:<LTS>-slim AS dashboard` that enables corepack, copies `dashboard/`, and runs `pnpm install --frozen-lockfile && pnpm build`. In the Rust stage, `COPY --from=dashboard /dashboard/dist /dashboard-dist` and set `ENV DASHBOARD_DIST=/dashboard-dist` before `cargo install`. Run `docker build -f src/Dockerfile .` locally if Docker is available and expect success.
- [ ] **Step 3: Docs.**
  - `README.md`: dashboard section (URL, what it shows, API key behaviour), new endpoints, `SKIP_DASHBOARD_BUILD` and `DASHBOARD_DIST`, Node/pnpm prerequisite.
  - `AGENTS.md`: layout row for `dashboard/`, reserved names (`status`, `dashboard`), the `pnpm` commands in the Commands block, and a note that shadcn-svelte CLI commands are run by the user.
  - `dashboard/README.md`: dev loop (`pnpm dev` with proxy to `cargo run`), tests, how it's embedded.
- [ ] **Step 4: Full verification.** Run every command in Global Constraints, plus `cd dashboard && pnpm check && pnpm test && pnpm build`, and a plain `cargo build` without the skip flag. All should pass.
- [ ] **Step 5: Commit** `ci: build and check the dashboard; docs for dashboard`
