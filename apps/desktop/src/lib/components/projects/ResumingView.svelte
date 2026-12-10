<script lang="ts">
  import { Button } from '#lib/components/ui/button/index.js';
  import { Skeleton } from '#lib/components/ui/skeleton/index.js';
  import type { PastSession } from '#lib/bindings.js';

  let {
    past,
    failure,
    onRetry
  }: { past: PastSession; failure: string | null; onRetry: () => void } = $props();
</script>

<div class="flex flex-1 flex-col">
  <div class="flex items-center gap-2 border-b border-border px-3 py-2 text-sm">
    <strong class="truncate">{past.title ?? 'Untitled session'}</strong>
  </div>
  <div class="flex flex-1 flex-col gap-3 p-4 text-sm">
    {#if failure}
      <p class="text-red-400">This session could not be resumed: {failure}</p>
      <Button variant="outline" size="sm" class="self-start" onclick={onRetry}>Retry</Button>
    {:else}
      <p class="text-xs text-muted-foreground">Loading history…</p>
      <Skeleton class="h-4 w-2/3" />
      <Skeleton class="h-4 w-1/2" />
      <Skeleton class="h-16 w-full" />
      <Skeleton class="h-4 w-3/4" />
    {/if}
  </div>
</div>
