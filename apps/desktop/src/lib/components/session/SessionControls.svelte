<script lang="ts">
  import { Button } from '#lib/components/ui/button/index.js';
  import StatusBadge from '#lib/components/StatusBadge.svelte';
  import type { SessionStatus } from '#lib/sessions/status.js';

  let {
    status,
    running,
    starting,
    onStop,
    onRestart
  }: {
    status: SessionStatus;
    running: boolean;
    starting: boolean;
    onStop: () => void;
    onRestart: () => void;
  } = $props();
</script>

<StatusBadge {status} />
{#if running}
  <Button variant="outline" size="sm" onclick={onStop}>Stop</Button>
{:else}
  <Button variant="outline" size="sm" onclick={onRestart} disabled={starting}>
    Start Claude again
  </Button>
{/if}
