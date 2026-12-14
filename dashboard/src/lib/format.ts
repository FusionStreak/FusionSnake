export const LOW_SAMPLE_GAMES = 20

export function arenaLink(gameId: string, source: string): string | null {
  return source === 'official_arena'
    ? `https://arena.battlesnake.com/games/${encodeURIComponent(gameId)}`
    : null
}

export function shortHash(h: string | null): string {
  return h ? `${h.slice(0, 4)}…` : 'unknown'
}

export function isLowSample(games: number): boolean {
  return games < LOW_SAMPLE_GAMES
}

/** Parse a server timestamp. SQLite rows use `YYYY-MM-DD HH:MM:SS` (UTC, no zone), which `Date` would read as local time. */
export function parseTime(s: string): Date {
  return new Date(/^\d{4}-\d\d-\d\d \d\d:\d\d:\d\d$/.test(s) ? `${s.replace(' ', 'T')}Z` : s)
}

export function timeAgo(iso: string, now: Date = new Date()): string {
  const secs = Math.max(0, Math.floor((now.getTime() - parseTime(iso).getTime()) / 1000))
  if (secs < 60) return `${secs}s ago`
  const mins = Math.floor(secs / 60)
  if (mins < 60) return `${mins}m ago`
  const hours = Math.floor(mins / 60)
  if (hours < 24) return `${hours}h ago`
  return `${Math.floor(hours / 24)}d ago`
}

/** A percentage (already 0-100) to one decimal with a `%` sign; non-numbers pass through. */
export function percent(v: unknown): string {
  return typeof v === 'number' ? `${v.toFixed(1)}%` : String(v)
}

/** A number with an explicit sign (`+1.5`, `-0.3`) to `digits` decimals; null is `-`. */
export function signed(v: number | null, digits: number): string {
  if (v === null) return '-'
  const t = v.toFixed(digits)
  return v > 0 ? `+${t}` : t
}
