<script lang="ts">
  import { LineChart } from 'layerchart'
  import * as Card from '$lib/components/ui/card'
  import * as Chart from '$lib/components/ui/chart'
  import { parseTime, shortHash, signed } from '$lib/format'
  import { paramsChanges, seasonSegments } from '$lib/rating'
  import { dayTicks } from '$lib/win-rate'
  import type { RatingSeries } from '$lib/types'

  let { series: ratingSeries }: { series: RatingSeries[] } = $props()

  type Point = { t: number; rating: number; delta: number | null; hash: string | null }
  type Line = { key: string; label: string; color: string; data: Point[] }

  const COLORS = [1, 2, 3, 4, 5, 6].map((n) => `var(--series-${n})`)

  const chart = $derived.by(() => {
    const lines: Line[] = []
    const markers: number[] = []
    ratingSeries.forEach((s, i) => {
      const color = COLORS[i % COLORS.length]
      seasonSegments(s.points).forEach((seg, k) => {
        lines.push({
          key: `${s.leaderboard_id}-${k}`,
          label: s.name,
          color,
          data: seg.map((p) => ({
            t: parseTime(p.at).getTime(),
            rating: p.rating,
            delta: p.delta,
            hash: p.params_hash,
          })),
        })
      })
      for (const idx of paramsChanges(s.points)) markers.push(parseTime(s.points[idx].at).getTime())
    })
    const all = lines.flatMap((l) => l.data)
    const ts = all.map((p) => p.t)
    const ratings = all.map((p) => p.rating)
    const pad = ratings.length ? Math.max(5, (Math.max(...ratings) - Math.min(...ratings)) * 0.1) : 0
    const yDomain: [number, number] = ratings.length
      ? [Math.floor(Math.min(...ratings) - pad), Math.ceil(Math.max(...ratings) + pad)]
      : [0, 1]
    const ticks = ts.length ? dayTicks(Math.min(...ts), Math.max(...ts)) : []
    const config = Object.fromEntries(
      lines.map((l) => [l.key, { label: l.label, color: l.color }]),
    ) satisfies Chart.ChartConfig
    const annotations = markers.map((t) => ({
      type: 'line' as const,
      x: t,
      props: { line: { class: 'stroke-muted-foreground', 'stroke-dasharray': '3 3' } },
    }))
    const legend = ratingSeries.map((s, i) => ({ id: s.leaderboard_id, name: s.name, color: COLORS[i % COLORS.length] }))
    return { lines, yDomain, ticks, config, annotations, legend, empty: all.length === 0 }
  })

  const fmtDay = (t: number) => new Date(t).toLocaleDateString(undefined, { month: 'short', day: 'numeric' })
</script>

<Card.Root>
  <Card.Header>
    <Card.Title>Arena rating</Card.Title>
  </Card.Header>
  <Card.Content class="flex flex-col gap-3">
    {#if chart.empty}
      <p class="text-sm text-muted-foreground">No Arena rating data for these filters</p>
    {:else}
      <Chart.Container config={chart.config} class="aspect-auto h-64 w-full">
        <LineChart
          x="t"
          y="rating"
          yDomain={chart.yDomain}
          series={chart.lines.map((l) => ({ key: l.key, label: l.label, color: l.color, data: l.data }))}
          annotations={chart.annotations}
          props={{
            xAxis: { ticks: chart.ticks, format: fmtDay },
            yAxis: { format: (v: number) => String(Math.round(v)) },
          }}
        >
          {#snippet tooltip()}
            <Chart.Tooltip labelFormatter={(v: number) => new Date(v).toLocaleString()}>
              {#snippet formatter({ value, name, item })}
                <!-- The tooltip hands over the series and value, not the point, so find it by rating. -->
                {@const pt = (item.config.data as Point[] | undefined)?.find((p) => p.rating === value)}
                <div class="flex w-full items-center gap-2">
                  <div class="size-2.5 shrink-0 rounded-[2px]" style:background-color={item.color}></div>
                  <span class="flex-1 text-muted-foreground">{name}</span>
                  <span class="font-mono font-medium text-foreground tabular-nums">
                    {Math.round(Number(value))}
                    {#if pt?.delta != null}
                      <span class="text-muted-foreground">({signed(pt.delta, 1)})</span>
                    {/if}
                    {#if pt?.hash}
                      <span class="text-muted-foreground">{shortHash(pt.hash)}</span>
                    {/if}
                  </span>
                </div>
              {/snippet}
            </Chart.Tooltip>
          {/snippet}
        </LineChart>
      </Chart.Container>
      <ul class="flex flex-wrap gap-x-4 gap-y-1 text-xs text-muted-foreground">
        {#each chart.legend as l (l.id)}
          <li class="flex items-center gap-1.5">
            <span class="size-2.5 rounded-sm" style:background-color={l.color}></span>
            <span>{l.name}</span>
          </li>
        {/each}
        <li class="flex items-center gap-1.5">
          <span class="w-3 border-t-2 border-dashed border-muted-foreground"></span>
          <span>Params changed</span>
        </li>
      </ul>
    {/if}
  </Card.Content>
</Card.Root>
