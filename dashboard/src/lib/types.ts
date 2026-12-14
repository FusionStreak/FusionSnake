// Mirrors the JSON served by src/responses.rs (snake_case, Option -> | null).

export type GameSource = 'official' | 'official_arena' | 'custom' | 'unknown'
// Serialized by serde `rename_all = "snake_case"`, so BattleRoyal is `battle_royal`.
export type GameType = 'standard' | 'solo' | 'battle_royal' | 'constrictor' | 'unknown'

export interface EngineStatus {
  name: string
  params_hash: string | null
  active_games: number
}

export interface StatusResponse {
  version: string
  started_at: string
  uptime_seconds: number
  auth_enabled: boolean
  engines: EngineStatus[]
}

export interface ActiveGameRecord {
  engine: string
  game_id: string
  source: GameSource
  game_type: GameType
  player_count: number
  last_turn: number
  started_at: string
  params_hash: string | null
}

export interface ActiveGamesResponse {
  data: ActiveGameRecord[]
  count: number
}

export interface ParamsComparisonRow {
  engine: string
  params_hash: string | null
  engine_version: string | null
  games: number
  wins: number
  losses: number
  draws: number
  win_rate: number
  avg_turns: number
  avg_max_length: number
  avg_placement: number | null
  avg_rating_delta: number | null
  first_played: string
  last_played: string
}

export interface ParamsComparisonResponse {
  data: ParamsComparisonRow[]
  count: number
}

export interface StatsHistoryRecord {
  engine: string
  game_id: string
  won: boolean
  is_draw: boolean
  total_turns: number
  total_food_eaten: number
  source: GameSource
  game_type: GameType
  player_count: number | null
  max_length_reached: number
  recorded_at: string
  params_hash: string | null
  engine_version: string | null
  placement: number | null
  death_turn: number | null
  death_cause: string | null
  rating_after: number | null
  rating_delta: number | null
  cumulative_wins: number
  cumulative_games: number
  cumulative_win_rate: string
}

export interface PaginatedStatsHistory {
  data: StatsHistoryRecord[]
  count: number
}

export interface ParamsSetRecord {
  params_hash: string
  params: Record<string, unknown>
  first_seen: string
  last_activated: string
}

export interface ParamsHistoryResponse {
  data: ParamsSetRecord[]
  count: number
}

export interface DeathCauseCount {
  cause: string
  count: number
}

export interface TurnBucket {
  start: number
  count: number
}

export interface DeathStats {
  games: number
  survived: number
  causes: DeathCauseCount[]
  turn_buckets: TurnBucket[]
}

export interface RatingPointRecord {
  at: string
  season_id: string
  rating: number
  smoothed: number
  delta: number | null
  game_id: string | null
  params_hash: string | null
}

export interface RatingSeries {
  engine: string
  leaderboard_id: string
  name: string
  game_type: GameType
  players: number
  points: RatingPointRecord[]
}

export interface RatingSeriesResponse {
  series: RatingSeries[]
}
