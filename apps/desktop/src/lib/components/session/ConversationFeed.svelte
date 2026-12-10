<script lang="ts">
  import { Button } from '#lib/components/ui/button/index.js';
  import type { Entry } from '#lib/sessions/conversation.js';
  import ArrowDown from '@lucide/svelte/icons/arrow-down';
  import { VList, type VListHandle } from 'virtua/svelte';
  import FeedEntry from './FeedEntry.svelte';
  import WorkGroup from './WorkGroup.svelte';
  import { feedItems, type FeedItem } from '#lib/sessions/feed.js';
  import type { Unfolded } from '#lib/sessions/unfolded.svelte.js';

  let {
    entries,
    live,
    unfolded,
    onAllow,
    onDeny
  }: {
    entries: readonly Entry[];
    live: boolean;
    unfolded: Unfolded;
    onAllow: (requestId: string) => void;
    onDeny: (requestId: string) => void;
  } = $props();

  const NEAR_BOTTOM = 48;

  const items = $derived(feedItems(entries, live));
  let list = $state<VListHandle>();
  let atBottom = $state(true);

  function followScroll(offset: number) {
    if (list) {
      atBottom = offset + list.getViewportSize() >= list.getScrollSize() - NEAR_BOTTOM;
    }
  }

  function toLatest() {
    if (items.length > 0) {
      list?.scrollToIndex(items.length - 1, { align: 'end' });
    }
    atBottom = true;
  }

  $effect(() => {
    if (entries.length > 0 && atBottom) {
      toLatest();
    }
  });
</script>

<section class="relative flex min-h-0 flex-1 flex-col">
  <VList
    data={items}
    getKey={(item: FeedItem) => (item.kind === 'work' ? item.id : item.entry.id)}
    bind:this={list}
    onscroll={followScroll}
    class="flex-1"
  >
    {#snippet children(item: FeedItem)}
      <div class="px-3 py-1">
        {#if item.kind === 'work'}
          <WorkGroup id={item.id} entries={item.entries} {unfolded} {onAllow} {onDeny} />
        {:else}
          <FeedEntry entry={item.entry} {unfolded} {onAllow} {onDeny} />
        {/if}
      </div>
    {/snippet}
  </VList>
  {#if !atBottom}
    <Button
      variant="secondary"
      size="icon-sm"
      class="absolute bottom-3 left-1/2 -translate-x-1/2 rounded-full shadow-md"
      title="Scroll to the latest message"
      onclick={toLatest}
    >
      <ArrowDown />
    </Button>
  {/if}
</section>
