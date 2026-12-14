# FusionSnake dashboard

Svelte 5 + Vite + Tailwind + shadcn-svelte single-page app served by the Rust server at `/dashboard/`. It only talks to the server's existing HTTP API (`/status`, `/stats/*`, `/<engine>/config*`), so it has no backend of its own.

Requires Node.js 22+ and pnpm (the version is pinned by `packageManager` in `package.json`; use `corepack enable`).

## Dev loop

```bash
# terminal 1: the API (use SKIP_DASHBOARD_BUILD=1 to avoid building the SPA twice)
SKIP_DASHBOARD_BUILD=1 cargo run

# terminal 2
cd dashboard
pnpm install
pnpm dev
```

Open the URL Vite prints (served under `/dashboard/`). The dev server proxies API paths to `127.0.0.1:6666`, so the browser stays same-origin. (Opening `127.0.0.1:6666` directly in a browser fails with `ERR_UNSAFE_PORT`; to view the embedded build, run the server with `PORT=8080` instead.)

## Checks

```bash
pnpm check   # svelte-check + tsc for the Vite config
pnpm test    # vitest
pnpm build   # production bundle into dist/
```

CI runs all three in the `dashboard` job.

## How it is embedded

`build.rs` at the repo root produces the assets the server serves (via `rust-embed`):

- default: runs `pnpm install --frozen-lockfile` and `pnpm build` here and embeds `dist/`;
- `SKIP_DASHBOARD_BUILD=1`: embeds a placeholder page, no Node needed (any non-empty value other than `0`/`false` skips);
- `DASHBOARD_DIST=<dir>`: embeds an already-built directory (the Docker image builds the SPA in a Node stage and uses this).

The server serves `index.html` for `/dashboard` and `/dashboard/`, returns 404 for missing assets, and applies a stricter-than-API CSP only under `/dashboard`.

## Notes

- **Import JSON** on the params page takes a pasted or chosen params file (e.g. a tuning run's `best.json` / `promoted.json`), checks keys and types against the engine schema, and merges it into the form. Keys left out keep their values; nothing is saved until Save.
- **Load into form** in Params history copies a past set's recorded values into the form; it is disabled for the current set, and nothing is saved until Save.
- Save, reset, load and import results show as toasts (`svelte-sonner`, `<Toaster>` in `App.svelte`). Page-load errors stay inline, since they persist until fixed.
- The **Win rate** chart colours its 20-game rolling line by params set (categorical `--series-1..6` in `app.css`, in first-seen order; `unknown` is grey), draws a dashed line at each set's overall win rate, and a 50-game trend line. Helpers are in `src/lib/win-rate.ts`.
- The **Arena rating** chart (`/stats/rating`, one line per engine and leaderboard) and the **Deaths** panel (`/stats/deaths`) show Arena data. The games table adds placement, death and rating change. They stay empty unless the server has `ARENA_API_TOKEN` set.
- Dark mode uses `mode-watcher` (`ModeWatcher` in `App.svelte`, toggle in `components/ModeToggle.svelte`). It follows the OS setting until toggled, then remembers the choice in `localStorage`. Its inline head script is disabled because the dashboard CSP blocks inline scripts.
- The API key is kept in `sessionStorage` (`fusion-snake.api-key`) and sent as `X-API-Key`. Any 401 clears it and prompts again.
- Add shadcn-svelte components with `pnpm dlx shadcn-svelte@latest add <component>`; run these by hand, not from automation.
