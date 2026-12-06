import type { GameSource, GameType } from './types'

export interface Filters {
  source: GameSource | 'all'
  gameType: GameType | 'all'
  mergeVersions: boolean
}

/** Build the query string for the stats endpoints. `'all'` filters are omitted. */
export function buildQuery(engine: string, f: Filters, extra: Record<string, string> = {}): string {
  const p = new URLSearchParams({ engine })
  if (f.source !== 'all') p.set('source', f.source)
  if (f.gameType !== 'all') p.set('game_type', f.gameType)
  if (f.mergeVersions) p.set('merge_versions', 'true')
  for (const [k, v] of Object.entries(extra)) p.set(k, v)
  return `?${p.toString()}`
}
