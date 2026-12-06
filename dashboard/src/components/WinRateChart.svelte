<script lang="ts">
  import { LineChart } from 'layerchart'
  import * as Card from '$lib/components/ui/card'
  import * as Chart from '$lib/components/ui/chart'
  import { LOW_SAMPLE_GAMES, parseTime, percent, shortHash } from '$lib/format'
  import {
    dayTicks,
    hashColors,
    hashWinRates,
    paramsRuns,
    rollingWinRate,
    type GameLike,
  } from '$lib/win-rate'
  import type { StatsHistoryRecord } from '$lib/types'

  // `history` is newest first, as served.
  let { history }: { history: StatsHistoryRecord[] } = $props()

  const TREND_GAMES = 50
  const TREND_COLOR = 'var(--foreground)'

  type Point = { t: number; rate: number }
  type Series = { key: string; label: string; color: string; data: Point[]; props?: Record<string, unknown> }


  const chart = $derived.by(() => {
    const games: GameLike[] = [...history]
      .reverse() // chronological
      .map((g) => ({ t: parseTime(g.recorded_at).getTime(), won: g.won, hash: g.params_hash }))
    const wins = games.map((g) => g.won)
    const rate = rollingWinRate(wins)
    const trend = rollingWinRate(wins, TREND_GAMES)
    const colors = hashColors(games)
    const rates = hashWinRates(games)
    const last = games.length - 1

    const series: Series[] = []
    paramsRuns(games).forEach((run, i) => {
      const color = colors.get(run.hash)!
      // Share the next run's first point so the line has no gaps between segments.
      const end = Math.min(run.end + 1, last)
      series.push({
        key: `seg-${i}`,
        label: `Win rate · ${shortHash(run.hash)}`,
        color,
        data: games.slice(run.start, end + 1).map((g, k) => ({ t: g.t, rate: rate[run.start + k] })),
      })
      const avg = rates.get(run.hash)!
      series.push({
        key: `lvl-${i}`,
        label: `Set avg · ${shortHash(run.hash)} (${avg.games} games)`,
        color,
        data: [
          { t: games[run.start].t, rate: avg.rate },
          { t: games[run.end].t, rate: avg.rate },
        ],
        props: { 'stroke-dasharray': '4 4' },
      })
    })
    series.push({
      key: 'trend',
      label: `Trend (last ${TREND_GAMES} games)`,
      color: TREND_COLOR,
      data: games.map((g, i) => ({ t: g.t, rate: trend[i] })),
    })

    const legend = [...colors].map(([hash, color]) => ({ hash, color, ...rates.get(hash)! }))
    const ticks = games.length ? dayTicks(games[0].t, games[last].t) : []
    const config = Object.fromEntries(
      series.map((s) => [s.key, { label: s.label, color: s.color }]),
    ) satisfies Chart.ChartConfig
    return { games, series, legend, ticks, config }
  })

  const fmtDay = (t: number) => new Date(t).toLocaleDateString(undefined, { month: 'short', day: 'numeric' })
</script>

<Card.Root>
  <Card.Header>
    <Card.Title>Win rate (last {LOW_SAMPLE_GAMES} games)</Card.Title>
  </Card.Header>
  <Card.Content class="flex flex-col gap-3">
    {#if chart.games.length === 0}
      <p class="text-sm text-muted-foreground">No games recorded for these filters</p>
    {:else}
      <Chart.Container config={chart.config} class="aspect-auto h-64 w-full">
        <LineChart
          x="t"
          y="rate"
          yDomain={[0, 100]}
          series={chart.series}
          props={{
            xAxis: { ticks: chart.ticks, format: fmtDay },
            yAxis: { format: (v: number) => `${Math.round(v)}%` },
          }}
        >
          {#snippet tooltip()}
            <Chart.Tooltip labelFormatter={(v: number) => new Date(v).toLocaleString()}>
              {#snippet formatter({ value, name, item })}
                <div class="flex w-full items-center gap-2">
                  <div class="size-2.5 shrink-0 rounded-[2px]" style:background-color={item.color}></div>
                  <span class="flex-1 text-muted-foreground">{name}</span>
                  <span class="font-mono font-medium text-foreground tabular-nums">{percent(value)}</span>
                </div>
              {/snippet}
            </Chart.Tooltip>
          {/snippet}
        </LineChart>
      </Chart.Container>
      <ul class="flex flex-wrap gap-x-4 gap-y-1 text-xs text-muted-foreground">
        {#each chart.legend as l (l.hash)}
          <li class="flex items-center gap-1.5">
            <span class="size-2.5 rounded-sm" style:background-color={l.color}></span>
            <span class="font-mono text-foreground">{shortHash(l.hash)}</span>
            <span>· {Math.round(l.rate)}% ({l.games})</span>
          </li>
        {/each}
        <li class="flex items-center gap-1.5">
          <span class="h-0.5 w-3" style:background-color={TREND_COLOR}></span>
          <span>Trend (last {TREND_GAMES} games)</span>
        </li>
        <li class="flex items-center gap-1.5">
          <span class="w-3 border-t-2 border-dashed border-muted-foreground"></span>
          <span>Set average</span>
        </li>
      </ul>
    {/if}
  </Card.Content>
</Card.Root>
