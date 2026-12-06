<script lang="ts">
  import { parseHash } from '$lib/router'
  import Overview from './routes/Overview.svelte'
  import Params from './routes/Params.svelte'

  let route = $state(parseHash(window.location.hash))
</script>

<svelte:window onhashchange={() => (route = parseHash(window.location.hash))} />

<main class="p-4">
  {#if route.name === 'overview'}
    <Overview />
  {:else if route.name === 'params'}
    <Params engine={route.engine} query={route.query} />
  {:else}
    <p>Not found. <a class="underline" href="#/">Back to overview</a></p>
  {/if}
</main>
