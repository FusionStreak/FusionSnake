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
