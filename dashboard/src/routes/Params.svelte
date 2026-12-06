<script lang="ts">
  let { engine, query }: { engine: string; query: URLSearchParams } = $props()
</script>

<section data-query={query.toString()}>
  <h2 class="text-lg font-semibold">Params: {engine}</h2>
</section>
