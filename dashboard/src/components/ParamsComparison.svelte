<script lang="ts">
  import * as Card from '$lib/components/ui/card'
  import * as Table from '$lib/components/ui/table'
  import * as Tooltip from '$lib/components/ui/tooltip'
  import { isLowSample, shortHash, signed, timeAgo } from '$lib/format'
  import type { ParamsComparisonRow } from '$lib/types'

  let {
    rows,
    engine,
    currentHash,
    currentVersion,
    mergeVersions,
  }: {
    rows: ParamsComparisonRow[]
    engine: string
    currentHash: string | null
    currentVersion: string | null
    mergeVersions: boolean
  } = $props()

  function isCurrent(r: ParamsComparisonRow): boolean {
    if (!currentHash || r.params_hash !== currentHash) return false
    return mergeVersions || r.engine_version === currentVersion
  }
</script>

<Card.Root>
  <Card.Header>
    <Card.Title>Params comparison</Card.Title>
  </Card.Header>
  <Card.Content>
    {#if rows.length === 0}
      <p class="text-sm text-muted-foreground">No games recorded for these filters</p>
    {:else}
      <Tooltip.Provider>
        <Table.Root>
          <Table.Header>
            <Table.Row>
              <Table.Head>Params</Table.Head>
              <Table.Head>First seen</Table.Head>
              <Table.Head class="text-right">Games</Table.Head>
              <Table.Head class="text-right">Wins</Table.Head>
              <Table.Head class="text-right">Win rate</Table.Head>
              <Table.Head class="text-right">Avg turns</Table.Head>
              <Table.Head class="text-right">Avg max length</Table.Head>
              <Table.Head class="text-right">Avg place</Table.Head>
              <Table.Head class="text-right">Avg rating Δ</Table.Head>
              <Table.Head>Version</Table.Head>
            </Table.Row>
          </Table.Header>
          <Table.Body>
            {#each rows as r (`${r.params_hash}|${r.engine_version}`)}
              {@const low = isLowSample(r.games)}
              <Table.Row class={low ? 'opacity-50' : ''}>
                <Table.Cell class="font-mono">
                  {#if isCurrent(r)}<span title="Current params" aria-label="Current">★ </span>{/if}
                  {#if r.params_hash}
                    <a
                      class="underline"
                      href={`#/params/${encodeURIComponent(engine)}?hash=${r.params_hash}`}
                      title={r.params_hash}>{shortHash(r.params_hash)}</a
                    >
                  {:else}
                    {shortHash(null)}
                  {/if}
                </Table.Cell>
                <Table.Cell>{timeAgo(r.first_played)}</Table.Cell>
                <Table.Cell class="text-right">
                  {#if low}
                    <Tooltip.Root>
                      <Tooltip.Trigger>{r.games}</Tooltip.Trigger>
                      <Tooltip.Content>low sample</Tooltip.Content>
                    </Tooltip.Root>
                  {:else}
                    {r.games}
                  {/if}
                </Table.Cell>
                <Table.Cell class="text-right">{r.wins}</Table.Cell>
                <Table.Cell class="text-right">{r.win_rate.toFixed(1)}%</Table.Cell>
                <Table.Cell class="text-right">{r.avg_turns.toFixed(1)}</Table.Cell>
                <Table.Cell class="text-right">{r.avg_max_length.toFixed(1)}</Table.Cell>
                <Table.Cell class="text-right">{r.avg_placement === null ? '-' : r.avg_placement.toFixed(1)}</Table.Cell>
                <Table.Cell class="text-right">{signed(r.avg_rating_delta, 2)}</Table.Cell>
                <Table.Cell>{mergeVersions ? 'all' : (r.engine_version ?? 'unknown')}</Table.Cell>
              </Table.Row>
            {/each}
          </Table.Body>
        </Table.Root>
      </Tooltip.Provider>
    {/if}
  </Card.Content>
</Card.Root>
