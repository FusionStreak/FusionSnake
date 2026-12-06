import { LOW_SAMPLE_GAMES } from './format'

/**
 * Rolling win rate (percent) after each game, over the last `window` games.
 * `wins` is in chronological order; draws and losses are both `false`.
 * Early points use the games played so far.
 */
export function rollingWinRate(wins: boolean[], window: number = LOW_SAMPLE_GAMES): number[] {
  const out: number[] = []
  let inWindow = 0
  for (let i = 0; i < wins.length; i++) {
    if (wins[i]) inWindow++
    if (i >= window && wins[i - window]) inWindow--
    out.push((inWindow / Math.min(i + 1, window)) * 100)
  }
  return out
}

/** One game on the win-rate chart, in chronological order. */
export type GameLike = { t: number; won: boolean; hash: string | null }

/** A maximal run of consecutive games with the same params hash; `end` is inclusive. */
export type Run = { hash: string | null; start: number; end: number }

/** Split games into consecutive runs of the same params hash. */
export function paramsRuns(games: GameLike[]): Run[] {
  const runs: Run[] = []
  games.forEach((g, i) => {
    const last = runs.at(-1)
    if (last && last.hash === g.hash) last.end = i
    else runs.push({ hash: g.hash, start: i, end: i })
  })
  return runs
}

/** Win rate (percent) and game count per params hash, pooling every run of that hash. */
export function hashWinRates(games: GameLike[]): Map<string | null, { rate: number; games: number }> {
  const tally = new Map<string | null, { wins: number; games: number }>()
  for (const g of games) {
    const t = tally.get(g.hash) ?? { wins: 0, games: 0 }
    t.games++
    if (g.won) t.wins++
    tally.set(g.hash, t)
  }
  return new Map([...tally].map(([h, t]) => [h, { rate: (t.wins / t.games) * 100, games: t.games }]))
}

// Categorical, not the theme's single-hue `--chart-*` ramp, so adjacent sets are distinguishable.
const CHART_COLORS = [1, 2, 3, 4, 5, 6].map((n) => `var(--series-${n})`)
export const LEGACY_COLOR = 'var(--muted-foreground)'

/** A colour per params hash, cycling the `--series-*` palette in first-seen order; legacy rows are grey. */
export function hashColors(games: GameLike[]): Map<string | null, string> {
  const colors = new Map<string | null, string>()
  let next = 0
  for (const g of games) {
    if (colors.has(g.hash)) continue
    colors.set(g.hash, g.hash === null ? LEGACY_COLOR : CHART_COLORS[next++ % CHART_COLORS.length])
  }
  return colors
}

/**
 * Local-midnight ticks inside `[minT, maxT]`, one per day, thinned evenly to at most
 * `max`. Never before the first game (explicit ticks are not clipped to the plot);
 * a range with no midnight in it gets a single tick at `minT`.
 */
export function dayTicks(minT: number, maxT: number, max: number = 8): number[] {
  const all: number[] = []
  const d = new Date(minT)
  d.setHours(0, 0, 0, 0)
  if (d.getTime() < minT) d.setDate(d.getDate() + 1)
  while (d.getTime() <= maxT) {
    all.push(d.getTime())
    d.setDate(d.getDate() + 1)
  }
  if (all.length === 0) return [minT]
  const stride = Math.ceil(all.length / max)
  return all.filter((_, i) => i % stride === 0)
}
