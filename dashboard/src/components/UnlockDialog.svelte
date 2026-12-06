<script lang="ts">
  import * as Dialog from '$lib/components/ui/dialog'
  import { Button } from '$lib/components/ui/button'
  import { Input } from '$lib/components/ui/input'
  import { auth } from '$lib/auth.svelte'

  let { open = $bindable(false) }: { open: boolean } = $props()
  let value = $state('')

  function submit(e: SubmitEvent) {
    e.preventDefault()
    if (!value) return
    auth.save(value)
    value = ''
    open = false
  }
</script>

<Dialog.Root bind:open>
  <Dialog.Content>
    <form class="flex flex-col gap-4" onsubmit={submit}>
      <Dialog.Header>
        <Dialog.Title>Unlock</Dialog.Title>
        <Dialog.Description>
          Enter the API key. It is kept in this tab's session storage only.
        </Dialog.Description>
      </Dialog.Header>
      <Input type="password" placeholder="API key" autocomplete="off" bind:value />
      <Dialog.Footer>
        <Button type="submit" disabled={!value}>Unlock</Button>
      </Dialog.Footer>
    </form>
  </Dialog.Content>
</Dialog.Root>
