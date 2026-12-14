<script lang="ts">
  import { apiGet, UnauthorizedError } from '$lib/api'
  import { auth } from '$lib/auth.svelte'
  import { poll } from '$lib/poll.svelte'
  import { buildQuery, type Filters } from '$lib/query'
  import type {
    ActiveGameRecord,
    ActiveGamesResponse,
    DeathStats,
    PaginatedStatsHistory,
    ParamsComparisonResponse,
    ParamsComparisonRow,
    RatingSeries,
    RatingSeriesResponse,
    StatsHistoryRecord,
    StatusResponse,
  } from '$lib/types'
  import Filtersbar from '../components/Filters.svelte'
  import ActiveGames from '../components/ActiveGames.svelte'
  import ParamsComparison from '../components/ParamsComparison.svelte'
  import WinRateChart from '../components/WinRateChart.svelte'
  import RatingChart from '../components/RatingChart.svelte'
  import DeathsPanel from '../components/DeathsPanel.svelte'
  import RecentGames from '../components/RecentGames.svelte'

  let { engine, status }: { engine: string; status: StatusResponse | null } = $props()

  let filters = $state<Filters>({ source: 'official_arena', gameType: 'all', players: 'all', mergeVersions: false })
  let games = $state<ActiveGameRecord[]>([])
  let rows = $state<ParamsComparisonRow[]>([])
  let history = $state<StatsHistoryRecord[]>([])
  let rating = $state<RatingSeries[]>([])
  let deaths = $state<DeathStats | null>(null)
  let error = $state<string | null>(null)
  let gamesError = $state<string | null>(null)

  const currentHash = $derived(status?.engines.find((e) => e.name === engine)?.params_hash ?? null)

  // Re-subscribes (and so re-fetches immediately) whenever the engine changes.
  $effect(() => {
    if (!engine) return
    const e = engine
    // Ignore responses that land after this effect was torn down (engine switch).
    let live = true
    const stop = poll(async () => {
      try {
        const res = await apiGet<ActiveGamesResponse>(
          `/status/active-games?engine=${encodeURIComponent(e)}`,
        )
        if (!live) return
        games = res.data
        gamesError = null
      } catch (err) {
        if (!live) return
        if (err instanceof UnauthorizedError) auth.rejected()
        else gamesError = err instanceof Error ? err.message : String(err)
      }
    }, 5000)
    return () => {
      live = false
      stop()
    }
  })

  // Re-subscribes whenever the engine or any filter changes.
  $effect(() => {
    if (!engine) return
    const e = engine
    const f = { ...filters }
    // Ignore responses that land after a filter or engine switch tore this effect down.
    let live = true
    const stop = poll(async () => {
      try {
        const [cmp, hist, rate, dth] = await Promise.all([
          apiGet<ParamsComparisonResponse>(`/stats/params${buildQuery(e, f)}`),
          apiGet<PaginatedStatsHistory>(`/stats/history${buildQuery(e, { ...f, mergeVersions: false }, { limit: '1000' })}`),
          apiGet<RatingSeriesResponse>(`/stats/rating${buildQuery(e, { ...f, mergeVersions: false })}`),
          apiGet<DeathStats>(`/stats/deaths${buildQuery(e, { ...f, mergeVersions: false })}`),
        ])
        if (!live) return
        rows = cmp.data
        history = hist.data
        rating = rate.series
        deaths = dth
        error = null
      } catch (err) {
        if (!live) return
        error = err instanceof Error ? err.message : String(err)
      }
    }, 60000)
    return () => {
      live = false
      stop()
    }
  })
</script>

<div class="flex flex-col gap-4">
  <Filtersbar bind:filters />
  {#if error}
    <p class="text-sm text-destructive">Failed to load stats: {error}</p>
  {/if}
  {#if gamesError}
    <p class="text-sm text-destructive">Failed to load active games: {gamesError}</p>
  {/if}
  <ActiveGames {games} />
  <ParamsComparison
    {rows}
    {engine}
    {currentHash}
    currentVersion={status?.version ?? null}
    mergeVersions={filters.mergeVersions}
  />
  <WinRateChart {history} />
  <RatingChart series={rating} />
  <DeathsPanel {deaths} />
  <RecentGames {history} />
</div>
