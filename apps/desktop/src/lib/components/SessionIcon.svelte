<script lang="ts">
  import Circle from '@lucide/svelte/icons/circle';
  import History from '@lucide/svelte/icons/history';
  import LoaderCircle from '@lucide/svelte/icons/loader-circle';
  import Square from '@lucide/svelte/icons/square';
  import type { SessionStatus } from '#lib/sessions/status.js';

  let { status }: { status: SessionStatus | 'past' } = $props();

  const LABELS: Record<SessionStatus | 'past', string> = {
    starting: 'Starting',
    working: 'Claude is working',
    waiting: 'Waiting for you',
    idle: 'Ready for a prompt',
    ended: 'Stopped',
    failed: 'Failed',
    past: 'Past session, not running'
  };
</script>

<span class="flex size-3.5 shrink-0 items-center justify-center" title={LABELS[status]}>
  {#if status === 'working'}
    <LoaderCircle class="size-3.5 animate-spin text-green-500" />
  {:else if status === 'starting'}
    <LoaderCircle class="size-3.5 animate-spin text-muted-foreground" />
  {:else if status === 'waiting'}
    <span class="size-2 rounded-full bg-amber-400"></span>
  {:else if status === 'failed'}
    <span class="size-2 rounded-full bg-red-400"></span>
  {:else if status === 'idle'}
    <Circle class="size-3 text-muted-foreground" />
  {:else if status === 'ended'}
    <Square class="size-2.5 text-muted-foreground" />
  {:else}
    <History class="size-3.5 text-muted-foreground/70" />
  {/if}
</span>
