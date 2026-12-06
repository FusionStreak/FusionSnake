<script lang="ts">
  import * as Select from '$lib/components/ui/select'
  import { Switch } from '$lib/components/ui/switch'
  import { Label } from '$lib/components/ui/label'
  import type { Filters } from '$lib/query'

  let { filters = $bindable() }: { filters: Filters } = $props()

  const sources = [
    ['official_arena', 'Arena'],
    ['official', 'Official'],
    ['custom', 'Custom'],
    ['unknown', 'Unknown'],
    ['all', 'All sources'],
  ] as const
  const gameTypes = [
    ['all', 'All game types'],
    ['standard', 'Standard'],
    ['duel', 'Duel'],
    ['battle_royal', 'Battle royal'],
    ['constrictor', 'Constrictor'],
    ['unknown', 'Unknown'],
  ] as const

  const sourceLabel = $derived(sources.find(([v]) => v === filters.source)?.[1])
  const typeLabel = $derived(gameTypes.find(([v]) => v === filters.gameType)?.[1])
</script>

<div class="flex flex-wrap items-center gap-4">
  <Select.Root type="single" bind:value={filters.source}>
    <Select.Trigger class="w-40" aria-label="Source">{sourceLabel}</Select.Trigger>
    <Select.Content>
      {#each sources as [value, label] (value)}
        <Select.Item {value} {label}>{label}</Select.Item>
      {/each}
    </Select.Content>
  </Select.Root>
  <Select.Root type="single" bind:value={filters.gameType}>
    <Select.Trigger class="w-44" aria-label="Game type">{typeLabel}</Select.Trigger>
    <Select.Content>
      {#each gameTypes as [value, label] (value)}
        <Select.Item {value} {label}>{label}</Select.Item>
      {/each}
    </Select.Content>
  </Select.Root>
  <div class="flex items-center gap-2">
    <Switch id="merge-versions" bind:checked={filters.mergeVersions} />
    <Label for="merge-versions">Merge versions</Label>
  </div>
</div>
