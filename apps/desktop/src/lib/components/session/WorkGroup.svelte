<script lang="ts">
  import ChevronRight from '@lucide/svelte/icons/chevron-right';
  import LoaderCircle from '@lucide/svelte/icons/loader-circle';
  import * as Collapsible from '#lib/components/ui/collapsible/index.js';
  import type { Entry } from '#lib/sessions/conversation.js';
  import type { Unfolded } from '#lib/sessions/unfolded.svelte.js';
  import { workLabel, workSummary } from '#lib/sessions/feed.js';
  import FeedEntry from './FeedEntry.svelte';

  let {
    id,
    entries,
    unfolded,
    onAllow,
    onDeny
  }: {
    id: number;
    entries: readonly Entry[];
    unfolded: Unfolded;
    onAllow: (requestId: string) => void;
    onDeny: (requestId: string) => void;
  } = $props();

  const summary = $derived(workSummary(entries));
  const key = $derived(`work:${id}`);
  const open = $derived(unfolded.isOpen(key, summary.asking));
</script>

<Collapsible.Root
  {open}
  onOpenChange={(open: boolean) => unfolded.set(key, open)}
  class="group/work"
>
  <Collapsible.Trigger
    class="flex items-center gap-1.5 py-0.5 text-sm text-muted-foreground hover:text-foreground"
  >
    {#if summary.running}
      <LoaderCircle class="size-3.5 animate-spin" />
    {/if}
    <span>{workLabel(summary)}</span>
    <ChevronRight class="size-3.5 transition-transform group-data-[state=open]/work:rotate-90" />
  </Collapsible.Trigger>
  <Collapsible.Content class="mt-1 flex flex-col gap-1.5">
    {#if open}
      {#each entries as entry (entry.id)}
        <FeedEntry {entry} {unfolded} {onAllow} {onDeny} />
      {/each}
    {/if}
  </Collapsible.Content>
</Collapsible.Root>
