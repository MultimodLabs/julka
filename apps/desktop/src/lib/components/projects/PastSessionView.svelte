<script lang="ts">
  import History from '@lucide/svelte/icons/history';
  import type { PastSession } from '#lib/bindings.js';

  let { past, onResume }: { past: PastSession; onResume: (session: string) => void } = $props();
</script>

<div class="flex flex-1 flex-col items-center justify-center gap-2 text-sm text-muted-foreground">
  <History class="size-5" />
  <p class="text-foreground">{past.title ?? 'Untitled session'}</p>
  {#if past.updatedAt}
    <p class="text-xs">Last active {new Date(past.updatedAt).toLocaleString()}</p>
  {/if}
  <p class="text-xs">This session is not running. Resume it to see its history and continue.</p>
  <button onclick={() => onResume(past.id)}>Resume</button>
</div>
