# Dashboard design

Date: 2026-12-05
Status: approved

## Intent

A web dashboard served by the `fusion-snake` process itself, so the owner can
answer two questions quickly:

1. **Is the snake up and playing right now?** Server status and the games each
   engine is currently in.
2. **Did my last params change help?** Results grouped by the params set that
   played them, with enough sample-size context not to be fooled by noise.

It also gives an admin view of each engine's params, protected by the existing
`API_KEY`, and keeps a history of every params set that has been used.

The owner is the only intended user. Games are played on the Battlesnake Arena
(`arena.battlesnake.com`); play.battlesnake.com has been shut down.

## Goals

- One page that shows server status, active games, a params comparison and
  recent games for a selected engine.
- A params page per engine: view current params, edit and save them, reset to
  defaults, and browse past params sets with a diff against the previous one.
- Store every params set the server has run, keyed by its hash, so a hash in
  the comparison table can be opened to see its values.
- Served from the same binary and port as the Battlesnake API; no extra
  process or deployment step.

## Non-goals

- Game replay or board visualisation. The server does not store board state;
  games link out to `https://arena.battlesnake.com/games/{GAME_ID}` instead.
- Multi-user accounts, roles or sessions. `API_KEY` is the single admin secret.
- Per-turn analysis views (eval/search-time charts). The data exists in
  `turns` and can come later.
- Live push updates (SSE/WebSocket). Polling is enough for v1.

## Anti-goals

- Anything that slows `/move`. Dashboard work must never contend with move
  handling beyond a brief `ActiveGames` lock read.
- Per-engine UI code. The params editor must work for any engine from its
  OpenAPI schema, consistent with "engines stay transport-agnostic".
- Weakening the security headers for the Battlesnake and JSON API routes.

## Constraints (from the codebase)

- Auth is the `X-API-Key` header checked by `auth::ApiKey`. When `API_KEY` is
  unset, auth is disabled (dev mode).
- `/stats` and `/stats/history` are public; `/training/*` and
  `/<engine>/config` require the key.
- `SecurityHeaders` in `main.rs` sets `Content-Security-Policy: default-src
  'none'` and `X-Frame-Options: DENY` on every response. Dashboard responses
  need a policy that allows same-origin scripts, styles, images and `fetch`.
- `outcomes` already has `params_hash` (16-char hex FNV-1a of the serialized
  params), `source`, `game_type` and `engine_version`. Today the hash is
  computed at `/end` from the engine's current params; this design changes
  that (see "Params attribution").
- `GameSource` values: `official` (old play server), `official_arena`,
  `custom`, `unknown`. Only `official_arena` games get an arena link.
- `ActiveGames` is an in-memory `Arc<Mutex<HashMap<(engine, game_id),
  ActiveGame>>>` with `last_turn`, `started_at`, `source`, `game_type`, lengths.
- Schema changes go in `db::run_migrations()`, idempotent, data-preserving.
- Engine names must not collide with route prefixes; `dashboard` becomes
  reserved alongside `stats`, `training`, `api-doc`.
- New endpoints need `#[utoipa::path]`, an `ApiDoc` entry and `ToSchema`
  response structs. New stats-style endpoints take optional `?engine=`.
- CI runs clippy/test/doc with `--all-features --locked` and `-D warnings`.

## Approaches considered

**Frontend technology** (decided by the owner): a static Svelte single-page
app was chosen over Rust SSR (askama/maud + htmx) and plain HTML + vanilla JS.
The JSON API and header-based auth already exist, so a client-side app reuses
them directly; SSR would need cookie sessions and CSRF protection, and plain
JS gets unwieldy for a schema-driven form plus charts.

**Component library** (decided by the owner): shadcn-svelte. Components are
copied into the project as source (Bits UI + Tailwind v4), including a chart
component for the win-rate trend.

**Getting the build into the binary** (decided by the owner, option 1):

1. *`build.rs` runs the frontend build* — **chosen.** Always-current assets,
   nothing generated committed. Cost: Node/pnpm needed for Rust builds;
   mitigated by `SKIP_DASHBOARD_BUILD`.
2. *Commit built `dist/`* — rejected: minified diffs in git and stale
   dashboards when a rebuild is forgotten.
3. *Cargo feature `dashboard`* — rejected: `cargo run` lacks the dashboard
   by default, and CI's `--all-features` needs Node anyway.

## Design

### Frontend

- Location: `dashboard/` at the repo root. Vite + Svelte 5 + TypeScript,
  pnpm, Tailwind v4, shadcn-svelte. Plain Vite rather than SvelteKit: it's a
  single SPA with no server rendering.
- Served under `/dashboard/` (Vite `base: '/dashboard/'`). Client-side
  routing via hash (`#/`, `#/params/<engine>`) so the server only needs to
  serve `index.html` and static assets, with no history-API fallback.
- Pages:
  - **Overview** (`#/`): engine selector; status bar (version, uptime);
    active games (engine, game type, turn, started-ago, arena link); params
    comparison table; win-rate-over-time chart; recent games list.
  - **Params** (`#/params/<engine>`): current params rendered as a form
    generated from the engine's params schema in `/api-doc/openapi.json`
    (numbers, booleans, nested objects); Save (POST `/<engine>/config`) and
    Reset (POST `/<engine>/config/reset`) with a confirm dialog; validation
    errors from the 400 response shown inline. Below it, the params history
    list; selecting an entry shows its values and a diff against the previous
    set.
- Auth: a "Unlock" dialog asks for the API key, stored in `sessionStorage`,
  sent as `X-API-Key` on every request. A 401 clears it and re-prompts.
  Public data (status, active games, stats) renders without a key; admin
  views and key-protected data prompt for it. If the server reports that auth
  is disabled, the UI shows a visible "auth disabled" warning instead of
  prompting.
- Refresh: overview polls status/active games every 5 s and the rest every
  60 s, pausing while the tab is hidden.
- Comparison table rows: params hash (short), first seen, games, wins, win
  rate, avg turns, avg max length, engine version. A row is a **(params hash,
  engine version)** pair by default, so a code release with unchanged params
  doesn't masquerade as a params effect; a "merge versions" toggle groups by
  hash alone. The current row (current hash on the running version) is
  marked. Rows with fewer than ~20 games are visually de-emphasised as
  low-sample. Filters: source (default `official_arena`) and game type
  (default all, with standard/duel split available). The win-rate chart and
  recent-games list follow the same filters.
- Save on the params page shows "N games in progress" when the engine has
  active games, as a heads-up that those games keep their starting params.
- Validation errors (400 from `/<engine>/config`) are shown as a single
  message at the top of the form, not per field. *(Builder-check call: the
  error is one string built from `validate()`; per-field errors would change
  the `SnakeEngine` contract.)*

### Backend (Rust, `src/`)

New endpoints (all with OpenAPI docs and `ToSchema` response types):

- `GET /status` (public): server version, uptime, auth-enabled flag, engine
  names, and for each engine the current params hash.
- `GET /status/active-games?engine=` (public): list from `ActiveGames` —
  engine, game id, source, game type, last turn, started at. Copy out under
  the lock, then release before serialising.
- `GET /stats/params?engine=&source=&game_type=&merge_versions=` (public):
  outcomes grouped by `(engine, params_hash, engine_version)` (or
  `(engine, params_hash)` when `merge_versions=true`) with games, wins,
  losses, draws, avg turns, avg max length, first/last played. Null hash or
  version grouped as "unknown".
- `/stats/history` gains optional `source` and `game_type` filters; its
  cumulative totals are computed after filtering. *(Builder-check call: the
  chart must follow the overview filters or old play-server and custom games
  skew the arena trend.)*
- `GET /stats/recent?engine=&limit=` (public): most recent outcomes
  including `params_hash` and `source`. (Could extend `/stats/history` if it
  already carries what's needed; builder's call.)
- `GET /<engine>/config/history` (key-protected): stored params sets for the
  engine, newest first: hash, params JSON, first seen. Mounted by the generic
  engine routes, not per engine.

Params attribution (decided by the owner):

- `ActiveGame` gains `params_hash: Option<u64>`, set at `/start` from the
  engine's params at that moment. `/end` uses the stored hash; it falls back
  to hashing current params only when the game wasn't tracked.
- Existing `outcomes` rows are left as they are (attributed at end).

Params history storage:

- New table `params_sets (engine TEXT, params_hash TEXT, params TEXT NOT
  NULL, first_seen TEXT NOT NULL, PRIMARY KEY (engine, params_hash))`,
  created in `run_migrations()` with `CREATE TABLE IF NOT EXISTS`.
- Recorded with `INSERT OR IGNORE` at startup (each engine's loaded params)
  and after every successful `set_params`/`reset_params`. Uses the same
  `params_hash` function as `/end`, so hashes match `outcomes`. Writes are
  fire-and-forget via `TrainingLogger`.
- Hashes already in `outcomes` from before this change have no stored
  params; the UI shows "values not recorded" for them.

Serving the frontend:

- `build.rs` in the root package: if `SKIP_DASHBOARD_BUILD` is set, write a
  placeholder `index.html` into the embed directory; otherwise run `pnpm
  install --frozen-lockfile` and `pnpm build` in `dashboard/`, with
  `cargo:rerun-if-changed` on `dashboard/src`, `dashboard/index.html`, the
  package and lock files and Vite config. Build output goes to `OUT_DIR` (or
  `dashboard/dist`, git-ignored). A missing `pnpm` fails the build with a
  message pointing at `SKIP_DASHBOARD_BUILD`.
- Assets embedded with `rust-embed` (or equivalent) and served by a handler
  at `/dashboard/{path:.*}` with the right `Content-Type`; `/dashboard` and
  `/dashboard/` serve `index.html`. Hashed asset files get long cache
  headers; `index.html` gets `no-cache`.
- `SecurityHeaders` sets a dashboard CSP for `/dashboard` paths only, e.g.
  `default-src 'self'; img-src 'self' data:; style-src 'self'; script-src
  'self'; connect-src 'self'; frame-ancestors 'none'`, adjusted only as far
  as the built bundle requires. All other routes keep `default-src 'none'`.
- `dashboard` added to reserved engine names in `EngineRegistry`.

### Build, CI and deploy

- `src/Dockerfile`: add a Node stage (or install Node + pnpm in the builder)
  so `cargo install` runs the frontend build.
- CI: Rust jobs (clippy, test, docs) set `SKIP_DASHBOARD_BUILD=1` to stay
  fast and Node-free. A new `dashboard` job installs pnpm, runs
  `pnpm install --frozen-lockfile`, `pnpm check` (svelte-check), lint and
  `pnpm build`; it's added to `ci-success`'s `needs`.
- `typos` and `cargo machete` must stay clean; exclude `dashboard/` build
  output and lock files from `typos` if needed.

### Docs

Update `README.md` (dashboard route, `SKIP_DASHBOARD_BUILD`, Node/pnpm
prerequisite, new endpoints), `AGENTS.md` (layout row for `dashboard/`,
reserved name, build note, commands) and add `dashboard/README.md`.

## Left to the builder

- Exact Svelte component breakdown and file layout under `dashboard/src`.
- Chart choice within shadcn-svelte's chart component (win rate over time,
  optionally coloured by params set).
- Whether `/stats/recent` is a new endpoint or an extension of
  `/stats/history`.
- Exact low-sample threshold and polling intervals (defaults above).
- Placeholder page content for `SKIP_DASHBOARD_BUILD` builds.
