# Dashboard Win-Rate Chart and Params Load Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Colour-segment the win-rate chart by params set, add trendlines, thin the x-axis to daily ticks, and let a past params set be loaded into the form.

**Architecture:** Pure series-building helpers in `dashboard/src/lib/win-rate.ts`, unit tested with vitest. `WinRateChart.svelte` turns their output into layerchart `LineChart` series, each with its own `data`. The load button lives in `ParamsHistory.svelte` and reports back to `Params.svelte` through an `onload` callback, which sets `working`.

**Tech Stack:** Svelte 5, layerchart 2.16 (`series[].data`, `series[].props`, `xAxis.ticks` accepts an array), vitest.

**Spec:** `docs/superpowers/specs/2026-12-06-dashboard-winrate-and-params-load-design.md`

## Global Constraints

- No changes under `src/`, `crates/`, the DB or the engines.
- Commit messages use `chore(dashboard): …` only. No `feat`/`fix`, so release-please does not bump past 0.7.0.
- The primary line keeps the 20-game window (`LOW_SAMPLE_GAMES`). The trend window is 50 games.
- Colours are `var(--chart-1)` to `var(--chart-5)`, cycling by order of first appearance. A `null` hash uses `var(--muted-foreground)`.
- At most 8 x-axis ticks, all on local midnight, labelled with the short date.
- No shadcn CLI runs.

## Review Focus

- A single game, or all games on one day: the chart still renders, with one tick and no division by zero.
- A params set used, then replaced, then reused: it gets the same colour in both runs, and its flat line uses all of its games.
- All rows are legacy (`params_hash: null`): one grey segment, with the legend reading "legacy".
- Loading the set that is already current: the button is disabled.
- Loading a set and then clicking "Discard edits": the form returns to the current params.

---

### Task 1: Series helpers in `win-rate.ts`

**Files:**
- Modify: `dashboard/src/lib/win-rate.ts`
- Test: `dashboard/src/lib/win-rate.test.ts`

**Interfaces:**
- Produces:
  - `type GameLike = { t: number; won: boolean; hash: string | null }` (chronological input)
  - `type Run = { hash: string | null; start: number; end: number }`: indices into the games array, `end` inclusive
  - `paramsRuns(games: GameLike[]): Run[]`: maximal consecutive runs of the same hash
  - `hashWinRates(games: GameLike[]): Map<string | null, { rate: number; games: number }>`: rate in percent
  - `hashColors(games: GameLike[]): Map<string | null, string>`
  - `dayTicks(minT: number, maxT: number, max = 8): number[]`: local midnights in `[startOfDay(minT), maxT]`, evenly thinned to `max` or fewer, always including the first

- [ ] **Step 1: Write the failing tests** (add to `win-rate.test.ts`)

```ts
const g = (hash: string | null, won: boolean, t = 0) => ({ t, won, hash })

test('paramsRuns splits on hash change, including a reused hash', () => {
  expect(paramsRuns([g('a', true), g('a', false), g('b', true), g('a', true)])).toEqual([
    { hash: 'a', start: 0, end: 1 }, { hash: 'b', start: 2, end: 2 }, { hash: 'a', start: 3, end: 3 },
  ])
  expect(paramsRuns([])).toEqual([])
})
test('hashWinRates pools all runs of a hash', () => {
  const r = hashWinRates([g('a', true), g('b', false), g('a', false), g('a', true)])
  expect(r.get('a')).toEqual({ rate: (2 / 3) * 100, games: 3 })
  expect(r.get('b')).toEqual({ rate: 0, games: 1 })
})
test('hashColors cycles chart colours and greys legacy', () => {
  const hs = ['a', 'b', 'c', 'd', 'e', 'f'].map((h) => g(h, true))
  const c = hashColors([g(null, true), ...hs, g('a', true)])
  expect(c.get(null)).toBe('var(--muted-foreground)')
  expect(c.get('a')).toBe('var(--chart-1)')
  expect(c.get('e')).toBe('var(--chart-5)')
  expect(c.get('f')).toBe('var(--chart-1)')
})
test('dayTicks: one per local day, thinned, single day ok', () => {
  const d0 = new Date(2026, 0, 1, 15).getTime()
  expect(dayTicks(d0, d0)).toEqual([new Date(2026, 0, 1).getTime()])
  expect(dayTicks(d0, new Date(2026, 0, 3, 1).getTime())).toEqual([1, 2, 3].map((d) => new Date(2026, 0, d).getTime()))
  const long = dayTicks(d0, new Date(2026, 1, 9).getTime())
  expect(long.length).toBeLessThanOrEqual(8)
  expect(long[0]).toBe(new Date(2026, 0, 1).getTime())
})
```

- [ ] **Step 2: Run** `pnpm test -- win-rate`. Expected: FAIL (exports missing).
- [ ] **Step 3: Implement the helpers.** Step days with `setDate(+1)` on a local `Date`, not `+86_400_000`, so DST is handled. Thin with `stride = Math.ceil(n / max)` and keep every `stride`-th tick from index 0.
- [ ] **Step 4: Run** `pnpm test -- win-rate`. Expected: PASS.
- [ ] **Step 5: Commit** `chore(dashboard): add params-run and day-tick helpers for the win-rate chart`

### Task 2: Segmented, trended `WinRateChart`

**Files:**
- Modify: `dashboard/src/components/WinRateChart.svelte`

**Interfaces:**
- Consumes: all Task 1 exports, `rollingWinRate`, `shortHash`, `parseTime`, `LOW_SAMPLE_GAMES`.
- Props are unchanged (`history: StatsHistoryRecord[]`, newest first).

- [ ] **Step 1: Build the series.** Map the chronological games to `GameLike` (`hash: g.params_hash`). Compute `rate20 = rollingWinRate(wins)` and `rate50 = rollingWinRate(wins, 50)`. For each run `i`:
  - The segment series has key `seg-${i}` and data indices `start .. min(end + 1, last)` (sharing the boundary point), `{ t, rate: rate20[k] }`, in the hash colour.
  - The level series has key `lvl-${i}` and two points at `t[start]` and `t[end]`, with `rate` from `hashWinRates`, the hash colour and `props: { 'stroke-dasharray': '4 4' }`.
  - Add one `trend` series over all games with `rate50`, in `var(--foreground)` and labelled `Trend (last 50 games)`.
  - Pass `series` to `LineChart` and drop the top-level `{data}` / `y` reliance. Keep `x="t"` and `y="rate"`.
- [ ] **Step 2: Axis.** Set `props.xAxis = { ticks: dayTicks(min, max), format: (t) => new Date(t).toLocaleDateString(undefined, { month: 'short', day: 'numeric' }) }`.
- [ ] **Step 3: Legend.** Below the chart, render one swatch and `shortHash(hash)` (or "legacy" for `null`) per distinct hash, in first-seen order, followed by the win rate and game count, e.g. `a1b2c3d4 · 54% (120)`. Then add a trend swatch. Replace the hard-coded `config` with one built from these series so `Chart.Tooltip` labels resolve. Label segments as `Win rate · <short hash>` and level lines as `Set avg · <short hash>`.
- [ ] **Step 4: Verify.** Run `pnpm check && pnpm test && pnpm build`. Expected: all pass. Run the server with `SKIP_DASHBOARD_BUILD` unset and `PORT=8080` on a DB with games, open `/dashboard/`, and check: daily ticks, coloured segments, dashed set averages and the trend line. Take a screenshot if a browser tool is available.
- [ ] **Step 5: Commit** `chore(dashboard): colour win-rate chart by params set and add trendlines`

### Task 3: Load a past params set into the form

**Files:**
- Modify: `dashboard/src/components/ParamsHistory.svelte`, `dashboard/src/routes/Params.svelte`

**Interfaces:**
- `ParamsHistory` gains the prop `onload?: (params: Record<string, unknown>, hash: string) => void`.

- [ ] **Step 1:** In `ParamsHistory`, when `entry` is set and `onload` is given, show `<Button size="sm" disabled={entry.params_hash === currentHash}>Load into form</Button>` next to the "Changes vs" heading. Clicking it calls `onload(structuredClone($state.snapshot(entry.params)), entry.params_hash)`.
- [ ] **Step 2:** In `Params.svelte`, pass `onload` to set `working` to the params and `loadedFrom = hash`, then scroll to the top (`window.scrollTo({ top: 0, behavior: 'smooth' })`). While `loadedFrom && changes.length > 0`, show a muted line above the form: `Loaded <shortHash> into the form. Review, then Save to apply.` Clear `loadedFrom` on save, on discard and in `load()`.
- [ ] **Step 3: Verify.** Run `pnpm check && pnpm test`. Expected: pass. Manual check: load a past set, confirm the Save dialog lists the diff against current, then save. The current badge should move to that hash.
- [ ] **Step 4: Commit** `chore(dashboard): load a previous params set into the form`

### Task 4: Docs and full CI check

**Files:**
- Modify: `dashboard/README.md` (feature list, if it lists features)

- [ ] **Step 1:** Add a line each for the coloured, trended win-rate chart and for "Load into form".
- [ ] **Step 2:** Run the CI `dashboard` job: `pnpm install --frozen-lockfile && pnpm check && pnpm test && pnpm build`. Also run `typos`. Expected: all pass.
- [ ] **Step 3: Commit** `docs(dashboard): describe win-rate chart and params loading` together with the spec and this plan. `docs` does not trigger a release.
