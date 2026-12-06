<script lang="ts">
  import * as Card from '$lib/components/ui/card'
  import { Input } from '$lib/components/ui/input'
  import { Label } from '$lib/components/ui/label'
  import { Switch } from '$lib/components/ui/switch'
  import type { Field } from '$lib/params-schema'
  import ParamsForm from './ParamsForm.svelte'

  let { fields, values = $bindable() }: { fields: Field[]; values: Record<string, unknown> } = $props()

  function setNumber(key: string, e: Event) {
    const n = (e.currentTarget as HTMLInputElement).valueAsNumber
    if (!Number.isNaN(n)) values[key] = n
  }

  function setJson(key: string, e: Event) {
    const el = e.currentTarget as HTMLInputElement
    try {
      values[key] = JSON.parse(el.value)
      el.removeAttribute('aria-invalid')
    } catch {
      el.setAttribute('aria-invalid', 'true')
    }
  }
</script>

<div class="grid gap-4 sm:grid-cols-2">
  {#each fields as f (f.key)}
    {#if f.kind === 'object'}
      <Card.Root class="sm:col-span-2">
        <Card.Header><Card.Title>{f.label}</Card.Title></Card.Header>
        <Card.Content>
          <ParamsForm fields={f.children} bind:values={values[f.key] as Record<string, unknown>} />
        </Card.Content>
      </Card.Root>
    {:else}
      <div class="flex flex-col gap-1.5">
        <Label for={`p-${f.key}`}>{f.label}</Label>
        {#if f.kind === 'number'}
          <Input
            id={`p-${f.key}`}
            type="number"
            step={f.integer ? 1 : 'any'}
            value={values[f.key] as number}
            oninput={(e) => setNumber(f.key, e)}
          />
        {:else if f.kind === 'boolean'}
          <Switch id={`p-${f.key}`} bind:checked={values[f.key] as boolean} />
        {:else}
          <Input
            id={`p-${f.key}`}
            value={JSON.stringify(values[f.key])}
            onchange={(e) => setJson(f.key, e)}
          />
        {/if}
        {#if f.description}
          <p class="text-xs text-muted-foreground">{f.description}</p>
        {/if}
      </div>
    {/if}
  {/each}
</div>
