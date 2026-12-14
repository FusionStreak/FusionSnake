<script lang="ts">
  import * as Card from '$lib/components/ui/card'
  import * as Table from '$lib/components/ui/table'
  import { arenaLink, shortHash, signed, timeAgo } from '$lib/format'
  import type { StatsHistoryRecord } from '$lib/types'

  let { history }: { history: StatsHistoryRecord[] } = $props()

  const recent = $derived(history.slice(0, 20))

  const death = (r: StatsHistoryRecord) => {
    if (r.death_cause !== null) return r.death_turn === null ? r.death_cause : `${r.death_cause} @${r.death_turn}`
    return r.placement === 1 && r.death_turn === null ? 'survived' : '-'
  }

  const result = (r: StatsHistoryRecord) => (r.is_draw ? 'D' : r.won ? 'W' : 'L')
</script>

<Card.Root>
  <Card.Header>
    <Card.Title>Recent games</Card.Title>
  </Card.Header>
  <Card.Content>
    {#if recent.length === 0}
      <p class="text-sm text-muted-foreground">No games recorded for these filters</p>
    {:else}
      <Table.Root>
        <Table.Header>
          <Table.Row>
            <Table.Head>Result</Table.Head>
            <Table.Head>Game type</Table.Head>
            <Table.Head class="text-right">Players</Table.Head>
            <Table.Head class="text-right">Turns</Table.Head>
            <Table.Head class="text-right">Place</Table.Head>
            <Table.Head>Death</Table.Head>
            <Table.Head class="text-right">Rating Δ</Table.Head>
            <Table.Head>Params</Table.Head>
            <Table.Head>Played</Table.Head>
            <Table.Head>Arena</Table.Head>
          </Table.Row>
        </Table.Header>
        <Table.Body>
          {#each recent as r (r.game_id)}
            {@const link = arenaLink(r.game_id, r.source)}
            <Table.Row>
              <Table.Cell class="font-semibold">{result(r)}</Table.Cell>
              <Table.Cell>{r.game_type}</Table.Cell>
              <Table.Cell class="text-right">{r.player_count ?? '-'}</Table.Cell>
              <Table.Cell class="text-right">{r.total_turns}</Table.Cell>
              <Table.Cell class="text-right">{r.placement ?? '-'}</Table.Cell>
              <Table.Cell>{death(r)}</Table.Cell>
              <Table.Cell class="text-right">{signed(r.rating_delta, 1)}</Table.Cell>
              <Table.Cell class="font-mono" title={r.params_hash ?? ''}>{shortHash(r.params_hash)}</Table.Cell>
              <Table.Cell>{timeAgo(r.recorded_at)}</Table.Cell>
              <Table.Cell>
                {#if link}
                  <a class="underline" href={link} target="_blank" rel="noopener noreferrer">view</a>
                {:else}
                  <span class="text-muted-foreground">-</span>
                {/if}
              </Table.Cell>
            </Table.Row>
          {/each}
        </Table.Body>
      </Table.Root>
    {/if}
  </Card.Content>
</Card.Root>
