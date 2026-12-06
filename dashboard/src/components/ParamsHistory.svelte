<script lang="ts">
  import * as Card from '$lib/components/ui/card'
  import * as Table from '$lib/components/ui/table'
  import { Badge } from '$lib/components/ui/badge'
  import { Button } from '$lib/components/ui/button'
  import { shortHash, timeAgo } from '$lib/format'
  import { diffParams } from '$lib/params-diff'
  import type { ParamsSetRecord } from '$lib/types'

  let {
    entries,
    currentHash,
    initialHash = null,
    onload,
  }: {
    entries: ParamsSetRecord[]
    currentHash: string | null
    initialHash?: string | null
    /** Called with a copy of the selected set's params when "Load into form" is clicked. */
    onload?: (params: Record<string, unknown>, hash: string) => void
  } = $props()

  // Most recently activated first, so the previous activation is the next index.
  let picked = $state<string | null>(null)
  const selectedHash = $derived(picked ?? initialHash)
  const index = $derived(entries.findIndex((e) => e.params_hash === selectedHash))
  const entry = $derived(index >= 0 ? entries[index] : null)
  const previous = $derived(index >= 0 ? (entries[index + 1] ?? null) : null)
  const changes = $derived(entry ? diffParams(previous?.params ?? null, entry.params) : [])
  const values = $derived(entry ? diffParams(null, entry.params) : [])

  function show(v: unknown): string {
    return v === undefined ? '(none)' : JSON.stringify(v)
  }
</script>

<Card.Root>
  <Card.Header><Card.Title>Params history</Card.Title></Card.Header>
  <Card.Content class="flex flex-col gap-4">
    {#if entries.length === 0}
      <p class="text-sm text-muted-foreground">No params sets recorded yet.</p>
    {:else}
      <ul class="flex flex-col gap-1">
        {#each entries as e (e.params_hash)}
          <li>
            <Button
              variant={e.params_hash === selectedHash ? 'secondary' : 'ghost'}
              size="sm"
              class="w-full justify-start gap-3"
              onclick={() => (picked = e.params_hash)}
            >
              <span class="font-mono">{shortHash(e.params_hash)}</span>
              <span class="text-muted-foreground" title={`first seen ${e.first_seen}`}>{timeAgo(e.last_activated ?? e.first_seen)}</span>
              {#if e.params_hash === currentHash}<Badge>current</Badge>{/if}
            </Button>
          </li>
        {/each}
      </ul>
    {/if}

    {#if selectedHash && !entry}
      <p class="text-sm text-muted-foreground">
        Values not recorded for this params set (used before history tracking).
      </p>
    {:else if entry}
      <div class="flex flex-col gap-2">
        <div class="flex items-center gap-2">
          <h3 class="text-sm font-semibold">
            Changes vs {previous ? shortHash(previous.params_hash) : 'nothing (earliest recorded set)'}
          </h3>
          {#if onload}
            <Button
              size="sm"
              variant="outline"
              class="ml-auto"
              disabled={entry.params_hash === currentHash}
              onclick={() => onload(structuredClone($state.snapshot(entry.params)) as Record<string, unknown>, entry.params_hash)}
            >
              Load into form
            </Button>
          {/if}
        </div>
        {#if changes.length === 0}
          <p class="text-sm text-muted-foreground">No differences.</p>
        {:else}
          <Table.Root>
            <Table.Header>
              <Table.Row>
                <Table.Head>Param</Table.Head><Table.Head>Before</Table.Head><Table.Head>After</Table.Head>
              </Table.Row>
            </Table.Header>
            <Table.Body>
              {#each changes as c (c.path)}
                <Table.Row>
                  <Table.Cell class="font-mono">{c.path}</Table.Cell>
                  <Table.Cell>{show(c.before)}</Table.Cell>
                  <Table.Cell>{show(c.after)}</Table.Cell>
                </Table.Row>
              {/each}
            </Table.Body>
          </Table.Root>
        {/if}
        <h3 class="text-sm font-semibold">Values</h3>
        <Table.Root>
          <Table.Body>
            {#each values as v (v.path)}
              <Table.Row>
                <Table.Cell class="font-mono">{v.path}</Table.Cell>
                <Table.Cell>{show(v.after)}</Table.Cell>
              </Table.Row>
            {/each}
          </Table.Body>
        </Table.Root>
      </div>
    {/if}
  </Card.Content>
</Card.Root>
