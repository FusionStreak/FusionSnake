<script lang="ts">
  import { Badge } from '$lib/components/ui/badge'
  import type { StatusResponse } from '$lib/types'

  let { status, error = null }: { status: StatusResponse | null; error?: string | null } = $props()

  function formatUptime(secs: number): string {
    const d = Math.floor(secs / 86400)
    const h = Math.floor((secs % 86400) / 3600)
    const m = Math.floor((secs % 3600) / 60)
    if (d > 0) return `${d}d ${h}h`
    if (h > 0) return `${h}h ${m}m`
    return `${m}m`
  }
</script>

<div class="flex flex-wrap items-center gap-3 text-sm text-muted-foreground">
  {#if error}
    <Badge variant="destructive">Server unreachable: {error}</Badge>
  {/if}
  {#if status}
    <span>Version <span class="text-foreground">{status.version}</span></span>
    <span>Uptime <span class="text-foreground">{formatUptime(status.uptime_seconds)}</span></span>
    {#if !status.auth_enabled}
      <Badge variant="destructive">Auth disabled: no API_KEY set on the server</Badge>
    {/if}
  {:else if !error}
    <span>Connecting to server…</span>
  {/if}
</div>
