<script lang="ts">
  import { Button } from '#lib/components/ui/button/index.js';
  import type { Entry } from '#lib/sessions/conversation.js';
  import ArrowDown from '@lucide/svelte/icons/arrow-down';
  import { VList, type VListHandle } from 'virtua/svelte';
  import { Response } from '#lib/components/ai-elements/response/index.js';
  import PermissionCard from './PermissionCard.svelte';
  import ToolCall from './ToolCall.svelte';

  let {
    entries,
    onAllow,
    onDeny
  }: {
    entries: readonly Entry[];
    onAllow: (requestId: string) => void;
    onDeny: (requestId: string) => void;
  } = $props();

  const NEAR_BOTTOM = 48;

  let list = $state<VListHandle>();
  let atBottom = $state(true);

  function followScroll(offset: number) {
    if (list) {
      atBottom = offset + list.getViewportSize() >= list.getScrollSize() - NEAR_BOTTOM;
    }
  }

  function toLatest() {
    if (entries.length > 0) {
      list?.scrollToIndex(entries.length - 1, { align: 'end' });
    }
    atBottom = true;
  }

  $effect(() => {
    if (entries.length > 0 && atBottom) {
      toLatest();
    }
  });
</script>

<section class="feed">
  <VList
    data={[...entries]}
    getKey={(entry: Entry) => entry.id}
    bind:this={list}
    onscroll={followScroll}
    class="entries"
  >
    {#snippet children(entry: Entry)}
      <div class="entry">
        {#if entry.kind === 'prompt'}
          <p class="prompt">{entry.text}</p>
        {:else if entry.kind === 'text'}
          <Response content={entry.text} class="text-sm" />
        {:else if entry.kind === 'tool'}
          <ToolCall
            name={entry.name}
            input={entry.input}
            result={entry.result}
            permission={entry.permission}
            {onAllow}
            {onDeny}
          />
        {:else if entry.kind === 'permission'}
          <PermissionCard
            toolName={entry.toolName}
            input={entry.input}
            status={entry.permission.status}
            onAllow={() => onAllow(entry.permission.requestId)}
            onDeny={() => onDeny(entry.permission.requestId)}
          />
        {:else}
          <p class={['notice', { error: entry.tone === 'error' }]}>{entry.text}</p>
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

<style>
  .feed {
    position: relative;
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
  }

  .feed :global(.entries) {
    flex: 1;
  }

  .entry {
    padding: 5px 12px;
  }

  .prompt {
    color: #7fb4ff;
  }

  .notice {
    color: #999;
  }

  .error {
    color: #ff7b72;
  }
</style>
