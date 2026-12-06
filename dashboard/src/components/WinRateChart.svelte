<script lang="ts">
  import { LineChart } from 'layerchart'
  import * as Card from '$lib/components/ui/card'
  import * as Chart from '$lib/components/ui/chart'
  import { LOW_SAMPLE_GAMES, parseTime } from '$lib/format'
  import { rollingWinRate } from '$lib/win-rate'
  import type { StatsHistoryRecord } from '$lib/types'

  // `history` is newest first, as served.
  let { history }: { history: StatsHistoryRecord[] } = $props()

  const config = {
    rate: { label: `Win rate (last ${LOW_SAMPLE_GAMES} games)`, color: 'var(--chart-2)' },
  } satisfies Chart.ChartConfig

  const data = $derived.by(() => {
    const games = [...history].reverse() // chronological
    const rates = rollingWinRate(games.map((g) => g.won))
    return games.map((g, i) => ({ t: parseTime(g.recorded_at).getTime(), rate: rates[i] }))
  })

  const fmtDate = (t: number) => new Date(t).toLocaleDateString()
</script>

<Card.Root>
  <Card.Header>
    <Card.Title>{config.rate.label}</Card.Title>
  </Card.Header>
  <Card.Content>
    {#if data.length === 0}
      <p class="text-sm text-muted-foreground">No games recorded for these filters</p>
    {:else}
      <Chart.Container {config} class="aspect-auto h-64 w-full">
        <LineChart
          {data}
          x="t"
          y="rate"
          yDomain={[0, 100]}
          series={[{ key: 'rate', label: config.rate.label, color: config.rate.color }]}
          props={{
            xAxis: { format: fmtDate },
            yAxis: { format: (v: number) => `${Math.round(v)}%` },
          }}
        >
          {#snippet tooltip()}
            <Chart.Tooltip labelFormatter={(v: number) => new Date(v).toLocaleString()} />
          {/snippet}
        </LineChart>
      </Chart.Container>
    {/if}
  </Card.Content>
</Card.Root>
