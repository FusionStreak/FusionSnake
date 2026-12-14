# Arena game enrichment: design

Date: 2026-12-13
Status: draft, awaiting approval

## Intent

The server records what it can see from the Battlesnake API: result, turns, params, game type, player count. It cannot see how each snake died, where we placed, or how a game moved our rating. The Battlesnake Arena knows all three. This project records those facts per game, so the dashboard can show how game conditions and params sets shape the way games play out.

The user is the main audience: they want as much data together as possible to analyse the engine. A later, separate project merges the personal website's `/battlesnake` page into the dashboard (so stats UI is maintained in one place). This project should leave the data in a state that page can use, but does not build it.

## Goals

- For each game the Arena played against our snake, record:
  - our **placement** (1 = winner)
  - our **death**: turn and cause (or that we survived)
  - our **rating** after the game and the change from the previous rated game, for leaderboard games
- Keep rating history beyond the Arena's window. `/ratings` returns only the latest 500 points (on 2026-12-13 that covered 9 to 14 Dec). Once a point rolls off, our row is the only copy.
- Join these facts with existing per-game data (`params_hash`, `engine_version`, `player_count`, `game_type`) in SQL, so the stats endpoints can filter and aggregate by them.
- Show them in the dashboard: rating over time, death causes and death turns, placement.

## Non-goals

- Storing frames, boards or replays. The dashboard links to the Arena game viewer for those.
- Merging the website page (a later project).
- Enriching non-Arena games (custom runners, `fusion-arena` harness). Those have no Arena record.
- Storing anything about other snakes (names, deaths). The user looks at opponents through the linked Arena replay. Other snakes' data is read transiently during a fetch (to derive our placement) and then discarded.
- Historical rank (position in the standings). The Arena exposes only current rankings.

## Anti-goals

- **Looking like a scraper.** Every Arena request is authenticated with the user's API token and carries a User-Agent containing `FusionStreak` (the Arena maintainer asked for this). This applies even to endpoints that are public.
- **Copying Arena data wholesale.** Only the small derived facts above, all about our own snake, are stored.
- **Slowing the move path.** No Arena call may block `/start`, `/move` or `/end`.
- **Hammering the Arena.** One request per game for deaths, and the ratings window fetched in bulk, never per game. Respect `429` + `Retry-After`.
- **Leaking the token.** It lives only in server env, never in responses, logs or the dashboard bundle.

## Constraints

- Arena API facts, checked against live responses on 2026-12-13:
  - `GET /api/games/{id}` (public; token accepted) returns `Game` and `LastFrame`. Each `LastFrame.Snakes[]` has `ID` (the **per-game** snake ID, the same as `you.id` in our requests), `Name`, `Author`, and `Death` = `null` or `{Cause, Turn, EliminatedBy}`. `EliminatedBy` is a per-game snake ID or `""`. `Game.Created` is the creation time in microseconds since the epoch, as a string.
  - `GET /api/leaderboards/{lb}/entries/{snake}/ratings` (public) returns `points: [{game_created_at, display_score, smoothed_score}]`, oldest first, at most 500. Each point carries no game ID. Its `game_created_at` equals the game's creation time exactly, to the microsecond, which is how a point is matched to a game. `{snake}` is the **account** snake ID (not the per-game ID). It returns `404` if the snake has no entry in that leaderboard's current season.
  - `GET /api/leaderboards/{lb}/entries/{snake}/games` (public) returns games with `snakes[].placement` (account IDs), `created_at`, `finished_at`. Failed games are never listed.
  - `GET /api/leaderboards` (public) lists leaderboards with `game_type` and `match_size`. On 2026-12-13 there were four: Standard 11x11 (4 players), Duels 11x11 (Standard, 2 players), Royale 11x11 (4), Constrictor 11x11 (4). A leaderboard is therefore identified by (game type, player count), which is how the dashboard filters map to a rating series.
  - `ratings` and entry `games` accept a `season` query parameter, and the `ratings` response carries `season_id`.
  - Rate limits: per account when a token is sent (5x the anonymous limit). Over the limit returns `429` with `Retry-After`. "Finished games never change."
  - Token: created at arena.battlesnake.com Settings → API tokens. Only reads are needed; with public endpoints `games.read` is sufficient (the token's purpose is identification). Send `Authorization: Bearer <token>`.
- The server is one process with SQLite. Schema changes go in `db.rs` `run_migrations()`, idempotent, preserving production data (see AGENTS.md).
- Everything is attributed to an engine. Each engine is registered as its own Arena snake, so the mapping from engine to Arena account snake ID is per engine.
- Engine crates must not learn about the Arena. All of this lives in `src/`.
- The server crate has no HTTP client today. Any new dependency must pass `cargo deny` (licenses, bans, sources) and `cargo machete`.

## Approaches considered

1. **Store derived facts per game in SQLite (chosen).** A background job fetches each Arena game once and the ratings window periodically, and writes a few columns per game. Joins with params and player count in SQL; keeps rating history past the 500-point window. Costs: a new table, an HTTP client, a background task.
2. **Browser fetches from the Arena on demand.** The endpoints are public and send `Access-Control-Allow-Origin: *`, so no server change is needed. Rejected: aggregating across hundreds of games means hundreds of requests per page load, it cannot filter by params, and rating history is lost after 500 games. It also cannot carry the token without exposing it.
3. **Server proxy with a cache (in-memory or Valkey).** Keeps the token server-side, but has the same aggregation and rating-loss problems unless the cache is made permanent, at which point it is approach 1 with an extra service. Valkey was considered as the cache and rejected: single process, immutable data, and another service to run.

The user picked approach 1, with the requirement that requests are authenticated with an API key and identified via the User-Agent.

## Design

### Configuration

| Variable | Default | Meaning |
| --- | --- | --- |
| `ARENA_API_TOKEN` | _(unset)_ | Arena API token. Unset disables all Arena fetching (the feature is off; nothing else changes). |
| `ARENA_SNAKES` | _(unset)_ | Engine-to-Arena mapping, `engine=<account snake uuid>` pairs separated by commas, e.g. `standard=52bbc1d4-c9b2-47c8-8952-7e05339bbf9b`. Needed for ratings and placement. Engines not listed still get deaths enriched. |

Validated at startup: unknown engine names and malformed UUIDs are startup errors, matching how engine names are validated. The token is never logged.

User-Agent: `FusionSnake/<CARGO_PKG_VERSION> (FusionStreak; +https://github.com/FusionStreak/FusionSnake)`.

### Which games are Arena games

`outcomes.source = 'official_arena'` (detected from the `BattlesnakeArena` User-Agent). Only those rows are enriched.

### Our per-game snake ID

Matching our snake inside `LastFrame.Snakes` needs our per-game ID, which is `you.id` in every request. Record it: add nullable `outcomes.you_id`, written from `/end`'s `game_state.you.id`. Existing rows have it `NULL`; for those, fall back to matching by snake `Name` against the Arena snake's name (good enough for backfill; documented as best-effort).

### Schema

New table, one row per Arena game we played (keyed like everything else):

```sql
CREATE TABLE IF NOT EXISTS arena_games (
    engine          TEXT    NOT NULL,
    game_id         TEXT    NOT NULL,
    created_at_us   INTEGER,          -- Arena Game.Created, microseconds; joins rating points
    placement       INTEGER,          -- our placement, NULL if unknown
    death_turn      INTEGER,          -- our death turn, NULL if we survived
    death_cause     TEXT,             -- Arena Death.Cause, e.g. 'self-collision', NULL if we survived
    status          TEXT    NOT NULL, -- 'complete', 'pending' (game not finished) or 'missing' (404)
    fetched_at      TEXT    NOT NULL,
    PRIMARY KEY (engine, game_id)
);

-- Every rating point the Arena reports, whether or not we have an outcome
-- row for its game. This is the permanent rating history.
CREATE TABLE IF NOT EXISTS arena_ratings (
    engine          TEXT    NOT NULL,
    leaderboard_id  TEXT    NOT NULL,
    season_id       TEXT    NOT NULL,
    created_at_us   INTEGER NOT NULL,         -- game_created_at; joins arena_games.created_at_us
    display_score   REAL    NOT NULL,
    smoothed_score  REAL    NOT NULL,
    PRIMARY KEY (engine, leaderboard_id, created_at_us)
);

-- Leaderboards seen during discovery, so rating series can be filtered by
-- game type and player count.
CREATE TABLE IF NOT EXISTS arena_leaderboards (
    leaderboard_id  TEXT    PRIMARY KEY,
    name            TEXT    NOT NULL,
    game_type       TEXT    NOT NULL,         -- GameType::as_str() value, e.g. 'standard'
    match_size      INTEGER NOT NULL          -- players per game; 2 = Duels
);
```

Rating after a game and its change are not columns: they are read by joining `arena_games.created_at_us` to `arena_ratings`, and the change is the difference from the previous point in the same (engine, leaderboard, season), computed in SQL with `LAG()`. The first point of a season has no change (`NULL`), so a season reset never shows as a large fake swing.

Placement: derived from deaths when no entry games list is available (survivor = 1; others ranked by later death turn; equal turns share a placement). When the entry games list is available (snake mapped in `ARENA_SNAKES`), its `placement` is authoritative.

### Fetching

A new `arena` module in `src/` owns an HTTP client (with the token and User-Agent as default headers) and one long-running background task, started in `main` only when `ARENA_API_TOKEN` is set.

1. **After `/end`:** the handler sends `(engine, game_id)` on an in-process channel (non-blocking; a full channel drops the message, the sweep catches it). This keeps `/end` free of I/O.
2. **Game fetch:** the task waits a short delay (the Arena may still be finishing the game), calls `GET /api/games/{id}`, finds our snake in `LastFrame.Snakes`, and writes our death turn, cause and placement-from-deaths to `arena_games`. A game whose `Game.Status` is not `complete` is retried by the sweep.
3. **Ratings refresh:** for each mapped engine, on a timer (proposed every 15 minutes): discover the leaderboards that snake has an entry in (`GET /api/leaderboards`, then `ratings` per leaderboard; `404` = no entry; cache the set for a few hours), fetch each entry's `ratings`, and upsert every point into `arena_ratings` (all points, not only those matching an outcome). Also fetch the entry's `games` list to set authoritative `placement` on matching `arena_games` rows.
   - Only the current season is fetched. The Arena has no endpoint listing seasons (checked 2026-12-13), so earlier seasons cannot be discovered; history starts from the window available when the feature first runs.
4. **Sweep:** on startup and on the same timer, find Arena outcomes with no `arena_games` row (or not yet complete) and fetch them, oldest first, rate-limited. This backfills existing history. Rating backfill reaches back only as far as the Arena's 500-point window.
5. **Errors:** `429` sleeps for `Retry-After` and continues. `404` on a game marks it so it is not retried forever (`fetched_at` set, fields `NULL`). Other errors are logged and retried on the next sweep with backoff. Nothing panics.

### API

- `GET /stats/history` and `GET /outcomes`-style records gain `placement`, `death_turn`, `death_cause`, `rating_after`, `rating_delta` (all nullable), via `LEFT JOIN`s on `arena_games` and `arena_ratings`.
- `GET /stats/params` gains `avg_placement` and `avg_rating_delta` per params set (nullable when no enriched games).
- New `GET /stats/deaths` (`engine`, `source`, `game_type`, `players` filters, plus optional `params_hash`): counts of our death causes, and a histogram of our death turns. Public like the other `/stats` endpoints.
- New `GET /stats/rating` (`engine`, `game_type`, `players`): the rating series for each leaderboard matching the filters (leaderboard = game type + player count), each with its points over time, `season_id`, rating change, and the `params_hash` of the matching game where there is one. With no game type/players filter it returns one series per leaderboard the engine is on. A `source` other than `official_arena` returns no series.
- All with `#[utoipa::path]`, `ApiDoc` entries and `ToSchema` response types.

### Dashboard

- **Rating chart:** rating over time, one line per series returned (so filtering to Standard + 2 players shows just the Duels rating), with markers where the params hash changes and a break at season boundaries.
- **Deaths panel:** death-cause breakdown and death-turn histogram for the current filters.
- **Recent games table:** add placement, death cause/turn and rating change columns.
- **Params comparison table:** add average placement and average rating change.
- All respect the existing filters (source, game type, players, merge versions).

## Left to the builder

- HTTP client crate. Prefer one that fits the actix/tokio stack and passes `cargo deny` (`awc` or `reqwest` with rustls).
- Channel and timer mechanics, delays, backoff numbers.
- Exact chart components and layout, following the existing dashboard style.
- Whether the name-matching fallback for legacy rows is worth keeping if it proves unreliable.

## Docs to update

`README.md` (env vars, routes), `AGENTS.md` (layout: new `arena` module, the User-Agent/token rule), dashboard README if views change.
