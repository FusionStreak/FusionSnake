import type { GameSource, GameType } from './types'

export interface Filters {
  source: GameSource | 'all'
  gameType: GameType | 'all'
  /** Snakes at the start of the game, as a string for the select (`'2'` is Duels). */
  players: string
  mergeVersions: boolean
}

/** Build the query string for the stats endpoints. `'all'` filters are omitted. */
export function buildQuery(engine: string, f: Filters, extra: Record<string, string> = {}): string {
  const p = new URLSearchParams({ engine })
  if (f.source !== 'all') p.set('source', f.source)
  if (f.gameType !== 'all') p.set('game_type', f.gameType)
  if (f.players !== 'all') p.set('players', f.players)
  if (f.mergeVersions) p.set('merge_versions', 'true')
  for (const [k, v] of Object.entries(extra)) p.set(k, v)
  return `?${p.toString()}`
}
