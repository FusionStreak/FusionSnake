<script lang="ts">
  import { apiGet, UnauthorizedError } from '$lib/api'
  import { auth } from '$lib/auth.svelte'
  import { poll } from '$lib/poll.svelte'
  import { parseHash } from '$lib/router'
  import type { StatusResponse } from '$lib/types'
  import { Badge } from '$lib/components/ui/badge'
  import { Button } from '$lib/components/ui/button'
  import * as Select from '$lib/components/ui/select'
  import Overview from './routes/Overview.svelte'
  import Params from './routes/Params.svelte'
  import StatusBar from './components/StatusBar.svelte'
  import UnlockDialog from './components/UnlockDialog.svelte'
  import ModeToggle from './components/ModeToggle.svelte'
  import { ModeWatcher } from 'mode-watcher'
  import { Toaster } from '$lib/components/ui/sonner'

  let route = $state(parseHash(window.location.hash))
  let status = $state<StatusResponse | null>(null)
  let statusError = $state<string | null>(null)
  let selected = $state<string | null>(null)
  let unlockOpen = $state(false)

  // The URL wins on the params page; otherwise the user's pick, else the first engine.
  const engine = $derived(
    route.name === 'params' ? route.engine : (selected ?? status?.engines[0]?.name ?? ''),
  )
  const engineNames = $derived(status?.engines.map((e) => e.name) ?? [])

  $effect(() => {
    let live = true
    const stop = poll(async () => {
      try {
        const res = await apiGet<StatusResponse>('/status')
        if (!live) return
        status = res
        statusError = null
      } catch (err) {
        if (!live) return
        if (err instanceof UnauthorizedError) auth.rejected()
        else statusError = err instanceof Error ? err.message : String(err)
      }
    }, 5000)
    return () => {
      live = false
      stop()
    }
  })

  $effect(() => {
    if (auth.needsKey) unlockOpen = true
  })

  function pickEngine(name: string) {
    selected = name
    if (route.name === 'params') window.location.hash = `#/params/${encodeURIComponent(name)}`
  }
</script>

<!-- The inline head script mode-watcher injects never runs in a client-only app and the
     dashboard CSP forbids inline scripts, so use the lite watcher. -->
<ModeWatcher disableHeadScriptInjection />
<Toaster position="bottom-right" />

<svelte:window onhashchange={() => (route = parseHash(window.location.hash))} />

<header class="flex flex-wrap items-center gap-4 border-b p-4">
  <h1 class="font-semibold">FusionSnake</h1>
  <nav class="flex gap-3 text-sm">
    <a class={route.name === 'overview' ? 'underline' : ''} href="#/">Overview</a>
    <a
      class={route.name === 'params' ? 'underline' : ''}
      href={`#/params/${encodeURIComponent(engine)}`}>Params</a
    >
  </nav>
  {#if engineNames.length > 0}
    <Select.Root type="single" value={engine} onValueChange={pickEngine}>
      <Select.Trigger class="w-44" aria-label="Engine">{engine}</Select.Trigger>
      <Select.Content>
        {#each engineNames as name (name)}
          <Select.Item value={name} label={name}>{name}</Select.Item>
        {/each}
      </Select.Content>
    </Select.Root>
  {/if}
  <div class="ml-auto flex items-center gap-3">
    {#if status && !status.auth_enabled}
      <Badge variant="destructive">auth disabled</Badge>
    {:else}
      <Button variant="outline" size="sm" onclick={() => (unlockOpen = true)}>
        {auth.key ? 'Unlocked' : 'Unlock'}
      </Button>
    {/if}
    <ModeToggle />
  </div>
</header>

<main class="flex flex-col gap-4 p-4">
  <StatusBar {status} error={statusError} />
  {#if route.name === 'overview'}
    <Overview {engine} {status} />
  {:else if route.name === 'params'}
    <Params engine={route.engine} query={route.query} {status} />
  {:else}
    <p>Not found. <a class="underline" href="#/">Back to overview</a></p>
  {/if}
</main>

<UnlockDialog bind:open={unlockOpen} />
