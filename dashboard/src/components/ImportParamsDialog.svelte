<script lang="ts">
  import { importParams } from '$lib/params-import'
  import type { Field } from '$lib/params-schema'
  import * as Alert from '$lib/components/ui/alert'
  import * as Dialog from '$lib/components/ui/dialog'
  import { Button } from '$lib/components/ui/button'
  import { Input } from '$lib/components/ui/input'
  import { Textarea } from '$lib/components/ui/textarea'

  let {
    open = $bindable(false),
    fields,
    working,
    onimport,
  }: {
    open: boolean
    fields: Field[]
    working: Record<string, unknown>
    onimport: (values: Record<string, unknown>) => void
  } = $props()

  let text = $state('')
  let error = $state<string | null>(null)

  $effect(() => {
    if (!open) {
      text = ''
      error = null
    }
  })

  async function pickFile(e: Event) {
    const file = (e.currentTarget as HTMLInputElement).files?.[0]
    if (!file) return
    try {
      text = await file.text()
      error = null
    } catch (err) {
      error = `Could not read ${file.name}: ${err instanceof Error ? err.message : String(err)}`
    }
  }

  function apply(e: SubmitEvent) {
    e.preventDefault()
    const result = importParams(text, fields, working)
    if (!result.ok) {
      error = result.error
      return
    }
    onimport(result.values)
    open = false
  }
</script>

<Dialog.Root bind:open>
  <Dialog.Content class="sm:max-w-2xl">
    <form class="flex flex-col gap-4" onsubmit={apply}>
      <Dialog.Header>
        <Dialog.Title>Import params JSON</Dialog.Title>
        <Dialog.Description>
          Paste a params object, such as a tuning run's <code>best.json</code> or <code>promoted.json</code>, or
          choose the file. Keys you leave out keep their current values. Nothing is saved until you press Save.
        </Dialog.Description>
      </Dialog.Header>
      {#if error}
        <Alert.Root variant="destructive">
          <Alert.Title>Can't import</Alert.Title>
          <Alert.Description>{error}</Alert.Description>
        </Alert.Root>
      {/if}
      <Input type="file" accept=".json,application/json" aria-label="Choose a JSON file" onchange={pickFile} />
      <Textarea
        class="h-72 font-mono text-xs"
        placeholder={'{ "eval_area_weight": 100, … }'}
        aria-label="Params JSON"
        aria-invalid={error ? true : undefined}
        spellcheck={false}
        bind:value={text}
      />
      <Dialog.Footer>
        <Button type="submit" disabled={!text.trim()}>Apply to form</Button>
      </Dialog.Footer>
    </form>
  </Dialog.Content>
</Dialog.Root>
