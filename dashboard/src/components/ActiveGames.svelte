<script lang="ts">
  import * as Card from '$lib/components/ui/card'
  import * as Table from '$lib/components/ui/table'
  import { arenaLink, timeAgo } from '$lib/format'
  import type { ActiveGameRecord } from '$lib/types'

  let { games }: { games: ActiveGameRecord[] } = $props()
</script>

<Card.Root>
  <Card.Header>
    <Card.Title>Active games</Card.Title>
  </Card.Header>
  <Card.Content>
    {#if games.length === 0}
      <p class="text-sm text-muted-foreground">No games in progress</p>
    {:else}
      <Table.Root>
        <Table.Header>
          <Table.Row>
            <Table.Head>Game type</Table.Head>
            <Table.Head class="text-right">Players</Table.Head>
            <Table.Head>Turn</Table.Head>
            <Table.Head>Started</Table.Head>
            <Table.Head>Arena</Table.Head>
          </Table.Row>
        </Table.Header>
        <Table.Body>
          {#each games as g (g.engine + g.game_id)}
            {@const link = arenaLink(g.game_id, g.source)}
            <Table.Row>
              <Table.Cell>{g.game_type}</Table.Cell>
              <Table.Cell class="text-right">{g.player_count}</Table.Cell>
              <Table.Cell>{g.last_turn}</Table.Cell>
              <Table.Cell>{timeAgo(g.started_at)}</Table.Cell>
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
