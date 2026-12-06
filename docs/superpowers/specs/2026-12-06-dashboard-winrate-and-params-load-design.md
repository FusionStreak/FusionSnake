# Dashboard: win-rate chart upgrades and loading past params

## Why

The aim is to tell at a glance whether a params change helped, and to roll back
to an earlier set quickly when it didn't.

## Goals

1. **Load a previous params set.** In Params history, the selected entry gets a
   "Load into form" button. It is disabled when that entry is the current set.
   Clicking it replaces the form's working values with that set's recorded
   params. The user then saves through the existing Save dialog, which shows the
   diff and the active-games warning. Nothing is applied without that
   confirmation.
2. **X-axis ticks.** Use at most one tick per calendar day, thinned evenly to
   about 8 ticks when the range is long. Labels are short dates. The tooltip
   keeps the full timestamp.
3. **Colour by params set.** The 20-game rolling win-rate line is split into
   segments, one per consecutive run of games with the same `params_hash`. Each
   hash gets one colour (`--chart-1..5`, cycling, assigned in order of first
   appearance). Legacy rows with no hash are drawn in muted grey. A legend lists
   the short hashes visible in the current chart.
4. **Trendlines (option C).**
   - A: a 50-game rolling win rate, drawn as a neutral foreground line.
   - B: for each run, a flat dashed line at that params set's overall win rate
     across all of its games in the loaded history, in the set's colour. The
     tooltip shows the rate and the game count.

## Non-goals

- No server, engine or DB changes. Everything the chart needs is already in
  `/stats/history` (`params_hash` per game) and `/{engine}/config/history`
  (full params per set).
- No WebSockets or SSE. Polling `/status` and active games every 5s reads only
  in-memory state, so it is cheap. WebSockets would also break `X-API-Key`
  header auth.

## Anti-goals

- Loading a past set must not silently change the live engine.
- The chart must stay readable. If more than about 5 sets are visible, colours
  repeat rather than adding more hues. The legend makes the mapping clear.

## Approaches (trendline)

- A: a longer rolling window only. Smooth, but it doesn't compare sets.
- B: a flat line per set at its win rate. A direct comparison, but it hides
  drift within a set.
- **C: both. Chosen by the user.**

## Builder's calls

- The series-building logic lives as pure functions in `lib/win-rate.ts`, with
  unit tests: run segmentation, per-hash rates, colour assignment and day ticks.
- B uses the loaded history (up to 1000 games) rather than `/stats/params`, so
  the flat lines match what is plotted.
- Adjacent segments share their boundary point so the line has no gaps.

## Release

All commits use non-releasing Conventional Commit types (`chore(dashboard): …`).
release-please therefore opens no release, and the version stays 0.7.0. The push
to `main` touches `dashboard/**`, which triggers `fusionsnake.yml`. That rebuilds
the image and re-pushes `ghcr.io/…/fusionsnake:0.7.0` and `:latest`, the same way
the recent `chore(deps)` commit did.
