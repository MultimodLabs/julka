<script lang="ts">
  import * as Alert from '#lib/components/ui/alert/index.js';
  import * as Dialog from '#lib/components/ui/dialog/index.js';
  import { Button } from '#lib/components/ui/button/index.js';
  import { Input } from '#lib/components/ui/input/index.js';
  import { Label } from '#lib/components/ui/label/index.js';
  import { Spinner } from '#lib/components/ui/spinner/index.js';
  import type { TicketLaunch } from '#lib/forges/ticket-launch.svelte.js';

  let { launch }: { launch: TicketLaunch } = $props();
</script>

<Dialog.Root
  open={launch.ticket !== null}
  onOpenChange={(open) => {
    if (!open) launch.cancel();
  }}
>
  <Dialog.Content>
    <Dialog.Header>
      <Dialog.Title>Start Claude on #{launch.ticket?.number}</Dialog.Title>
      <Dialog.Description>{launch.ticket?.title}</Dialog.Description>
    </Dialog.Header>
    <div class="flex flex-col gap-3">
      <div class="flex flex-col gap-1.5">
        <Label for="ticket-base">From branch</Label>
        <Input id="ticket-base" bind:value={launch.base} />
      </div>
      <div class="flex flex-col gap-1.5">
        <Label for="ticket-branch">New branch</Label>
        <Input id="ticket-branch" bind:value={launch.branch} />
      </div>
      {#if launch.failure}
        <Alert.Root variant="destructive">
          <Alert.Description>{launch.failure}</Alert.Description>
        </Alert.Root>
      {/if}
    </div>
    <Dialog.Footer>
      <Button variant="outline" onclick={() => launch.cancel()}>Cancel</Button>
      <Button onclick={() => void launch.launch()} disabled={launch.opening}>
        {#if launch.opening}<Spinner />{/if}
        Start Claude
      </Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>
