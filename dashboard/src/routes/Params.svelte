<script lang="ts">
  import { untrack } from 'svelte'
  import { toast } from 'svelte-sonner'
  import { apiGet, apiPost, UnauthorizedError } from '$lib/api'
  import { auth } from '$lib/auth.svelte'
  import { diffParams } from '$lib/params-diff'
  import { mergeParams } from '$lib/params-import'
  import { shortHash } from '$lib/format'
  import { fieldsFromSchema, paramsSchemaName, type Field } from '$lib/params-schema'
  import type { ActiveGamesResponse, ParamsHistoryResponse, ParamsSetRecord, StatusResponse } from '$lib/types'
  import * as AlertDialog from '$lib/components/ui/alert-dialog'
  import { Button } from '$lib/components/ui/button'
  import ParamsForm from '../components/ParamsForm.svelte'
  import ParamsHistory from '../components/ParamsHistory.svelte'
  import ImportParamsDialog from '../components/ImportParamsDialog.svelte'

  let {
    engine,
    query,
    status = null,
  }: { engine: string; query: URLSearchParams; status?: StatusResponse | null } = $props()

  let current = $state<Record<string, unknown> | null>(null)
  let working = $state<Record<string, unknown>>({})
  let fields = $state<Field[]>([])
  let history = $state<ParamsSetRecord[]>([])
  let activeGames = $state(0)
  let loadError = $state<string | null>(null)
  let busy = $state(false)
  let saveOpen = $state(false)
  let resetOpen = $state(false)
  let importOpen = $state(false)

  const authEnabled = $derived(status?.auth_enabled)
  const currentHash = $derived(status?.engines.find((e) => e.name === engine)?.params_hash ?? null)
  const changes = $derived(current ? diffParams(current, working) : [])

  let openapi: Promise<unknown> | null = null

  function fail(err: unknown, set: (m: string) => void) {
    if (err instanceof UnauthorizedError) auth.rejected()
    else set(err instanceof Error ? err.message : String(err))
  }

  async function load() {
    const e = engine
    try {
      const [cfg, hist, doc] = await Promise.all([
        apiGet<Record<string, unknown>>(`/${encodeURIComponent(e)}/config`),
        apiGet<ParamsHistoryResponse>(`/${encodeURIComponent(e)}/config/history`),
        (openapi ??= fetch('/api-doc/openapi.json').then((r) => r.json())),
      ])
      if (e !== engine) return
      const name = paramsSchemaName(doc, cfg)
      fields = name ? fieldsFromSchema(doc, name) : []
      current = cfg
      working = structuredClone(cfg)
      history = hist.data
      loadError = null
    } catch (err) {
      openapi = null
      fail(err, (m) => (loadError = m))
    }
  }

  async function refreshActive() {
    try {
      const res = await apiGet<ActiveGamesResponse>(
        `/status/active-games?engine=${encodeURIComponent(engine)}`,
      )
      activeGames = res.count
    } catch {
      activeGames = 0
    }
  }

  // Reload on engine, key or auth-mode change; wait for /status to know whether a key is needed.
  $effect(() => {
    void engine
    void auth.key
    const enabled = authEnabled
    if (enabled === undefined) return
    current = null
    if (enabled && !auth.key) {
      auth.rejected()
      return
    }
    untrack(load)
  })

  async function openSave() {
    await refreshActive()
    saveOpen = true
  }

  async function save() {
    busy = true
    try {
      await apiPost(`/${encodeURIComponent(engine)}/config`, working)
      saveOpen = false
      toast.success(`Params saved for ${engine}`, {
        description: activeGames > 0 ? 'Games in progress keep their starting params.' : 'New games use these values.',
      })
      await load()
    } catch (err) {
      saveOpen = false
      fail(err, (m) => toast.error('Params not saved', { description: m }))
    } finally {
      busy = false
    }
  }

  async function reset() {
    busy = true
    try {
      await apiPost(`/${encodeURIComponent(engine)}/config/reset`)
      resetOpen = false
      toast.success(`Params reset to defaults for ${engine}`)
      await load()
    } catch (err) {
      resetOpen = false
      fail(err, (m) => toast.error('Params not reset', { description: m }))
    } finally {
      busy = false
    }
  }

  function loadPast(params: Record<string, unknown>, hash: string) {
    // Older sets lack params added since; keep the current values for those.
    working = mergeParams($state.snapshot(current!), params)
    window.scrollTo({ top: 0, behavior: 'smooth' })
    toast.info(`Loaded ${shortHash(hash)} into the form`, { description: 'Review, then Save to apply.' })
  }

  function imported(values: Record<string, unknown>) {
    working = values
    toast.info('Imported JSON into the form', { description: 'Review, then Save to apply.' })
  }

  function discard() {
    working = $state.snapshot(current!)
  }

  function show(v: unknown): string {
    return v === undefined ? '(none)' : JSON.stringify(v)
  }
</script>

<section class="flex flex-col gap-4">
  <h2 class="text-lg font-semibold">Params: {engine}</h2>

  {#if loadError}
    <p class="text-sm text-destructive">Failed to load params: {loadError}</p>
  {/if}

  {#if current}
    {#if fields.length === 0}
      <p class="text-sm text-muted-foreground">No params schema found for this engine.</p>
    {:else}
      <ParamsForm {fields} bind:values={working} />
    {/if}
    <div class="flex gap-2">
      <Button disabled={busy || changes.length === 0} onclick={openSave}>Save</Button>
      <Button variant="outline" disabled={changes.length === 0} onclick={discard}>
        Discard edits
      </Button>
      <Button variant="outline" disabled={fields.length === 0} onclick={() => (importOpen = true)}>
        Import JSON
      </Button>
      <Button variant="destructive" class="ml-auto" disabled={busy} onclick={() => (resetOpen = true)}>
        Reset to defaults
      </Button>
    </div>
    <ParamsHistory entries={history} {currentHash} initialHash={query.get('hash')} onload={loadPast} />
  {:else if !loadError}
    <p class="text-sm text-muted-foreground">
      {authEnabled && !auth.key ? 'Enter the API key (Unlock) to view and edit params.' : 'Loading…'}
    </p>
  {/if}
</section>

<ImportParamsDialog bind:open={importOpen} {fields} {working} onimport={imported} />

<AlertDialog.Root bind:open={saveOpen}>
  <AlertDialog.Content>
    <AlertDialog.Header>
      <AlertDialog.Title>Save params?</AlertDialog.Title>
      <AlertDialog.Description>
        {#if activeGames > 0}
          {activeGames} {activeGames === 1 ? 'game' : 'games'} in progress will keep their starting params.
        {:else}
          These values apply to new games immediately.
        {/if}
      </AlertDialog.Description>
    </AlertDialog.Header>
    <ul class="flex flex-col gap-1 font-mono text-sm">
      {#each changes as c (c.path)}
        <li>{c.path}: {show(c.before)} → {show(c.after)}</li>
      {/each}
    </ul>
    <AlertDialog.Footer>
      <AlertDialog.Cancel>Cancel</AlertDialog.Cancel>
      <AlertDialog.Action disabled={busy} onclick={save}>Save</AlertDialog.Action>
    </AlertDialog.Footer>
  </AlertDialog.Content>
</AlertDialog.Root>

<AlertDialog.Root bind:open={resetOpen}>
  <AlertDialog.Content>
    <AlertDialog.Header>
      <AlertDialog.Title>Reset to defaults?</AlertDialog.Title>
      <AlertDialog.Description>
        All params for {engine} return to their default values. Games in progress keep their starting params.
      </AlertDialog.Description>
    </AlertDialog.Header>
    <AlertDialog.Footer>
      <AlertDialog.Cancel>Cancel</AlertDialog.Cancel>
      <AlertDialog.Action disabled={busy} onclick={reset}>Reset</AlertDialog.Action>
    </AlertDialog.Footer>
  </AlertDialog.Content>
</AlertDialog.Root>
