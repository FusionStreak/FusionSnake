<script lang="ts">
  import * as Card from '$lib/components/ui/card'
  import type { DeathStats } from '$lib/types'

  let { deaths }: { deaths: DeathStats | null } = $props()

  const view = $derived.by(() => {
    if (!deaths) return null
    const maxCause = Math.max(1, ...deaths.causes.map((c) => c.count))
    const maxBucket = Math.max(1, ...deaths.turn_buckets.map((b) => b.count))
    return { maxCause, maxBucket }
  })

  const label = (cause: string) => cause.replaceAll(/[-_]/g, ' ')
</script>

<Card.Root>
  <Card.Header>
    <Card.Title>Deaths</Card.Title>
  </Card.Header>
  <Card.Content class="flex flex-col gap-4">
    {#if !deaths || !view || deaths.games === 0}
      <p class="text-sm text-muted-foreground">No Arena game facts for these filters</p>
    {:else}
      <p class="text-sm text-muted-foreground">
        <span class="font-mono text-foreground tabular-nums">{deaths.survived}</span> survived of
        <span class="font-mono text-foreground tabular-nums">{deaths.games}</span> games
      </p>
      <div class="flex flex-col gap-1.5">
        <h3 class="text-xs font-medium text-muted-foreground">Cause</h3>
        {#each deaths.causes as c (c.cause)}
          <div class="flex items-center gap-2 text-sm">
            <span class="w-40 shrink-0 truncate capitalize">{label(c.cause)}</span>
            <div class="h-2 flex-1 rounded-sm bg-muted">
              <div class="h-2 rounded-sm bg-[var(--series-2)]" style:width="{(c.count / view.maxCause) * 100}%"></div>
            </div>
            <span class="w-8 text-right font-mono tabular-nums">{c.count}</span>
          </div>
        {/each}
      </div>
      {#if deaths.turn_buckets.length > 0}
        <div class="flex flex-col gap-1.5">
          <h3 class="text-xs font-medium text-muted-foreground">Death turn</h3>
          <div class="flex h-24 items-end gap-1">
            {#each deaths.turn_buckets as b (b.start)}
              <div class="flex h-full flex-1 flex-col items-center justify-end gap-1" title="{b.count} deaths from turn {b.start}">
                <div class="w-full rounded-sm bg-[var(--series-1)]" style:height="{(b.count / view.maxBucket) * 100}%"></div>
              </div>
            {/each}
          </div>
          <div class="flex gap-1 text-xs text-muted-foreground">
            {#each deaths.turn_buckets as b (b.start)}
              <span class="flex-1 text-center tabular-nums">{b.start}</span>
            {/each}
          </div>
        </div>
      {/if}
    {/if}
  </Card.Content>
</Card.Root>
