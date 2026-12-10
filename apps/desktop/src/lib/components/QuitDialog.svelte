<script lang="ts">
  import * as Alert from '#lib/components/ui/alert/index.js';
  import * as AlertDialog from '#lib/components/ui/alert-dialog/index.js';
  import { Spinner } from '#lib/components/ui/spinner/index.js';
  import type { Quitting } from '#lib/sessions/quitting.svelte.js';

  let { quitting }: { quitting: Quitting } = $props();
</script>

<AlertDialog.Root
  open={quitting.asking || quitting.stopping}
  onOpenChange={(open: boolean) => {
    if (!open && !quitting.stopping) quitting.cancel();
  }}
>
  <AlertDialog.Content
    escapeKeydownBehavior={quitting.stopping ? 'ignore' : 'close'}
    interactOutsideBehavior={quitting.stopping ? 'ignore' : 'close'}
  >
    <AlertDialog.Header>
      <AlertDialog.Title>
        {#if quitting.stopping}
          Stopping the agents…
        {:else if quitting.failure}
          Julka could not quit
        {:else}
          {quitting.working === 1 ? 'An agent is' : `${quitting.working} agents are`} still working
        {/if}
      </AlertDialog.Title>
      <AlertDialog.Description>
        Quitting Julka stops them. Their history stays on your disk, so you can resume them later.
      </AlertDialog.Description>
    </AlertDialog.Header>
    {#if quitting.failure}
      <Alert.Root variant="destructive">
        <Alert.Description>{quitting.failure}</Alert.Description>
      </Alert.Root>
    {/if}
    <AlertDialog.Footer>
      {#if quitting.stopping}
        <Spinner />
      {:else}
        <AlertDialog.Cancel>Keep working</AlertDialog.Cancel>
        <AlertDialog.Action onclick={() => void quitting.confirm()}>
          {quitting.failure ? 'Try again' : 'Quit and stop them'}
        </AlertDialog.Action>
      {/if}
    </AlertDialog.Footer>
  </AlertDialog.Content>
</AlertDialog.Root>
