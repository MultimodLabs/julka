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

<section class="relative flex min-h-0 flex-1 flex-col">
  <VList
    data={[...entries]}
    getKey={(entry: Entry) => entry.id}
    bind:this={list}
    onscroll={followScroll}
    class="flex-1"
  >
    {#snippet children(entry: Entry)}
      <div class="px-3 py-1">
        {#if entry.kind === 'prompt'}
          <p
            class="ml-auto w-fit max-w-[80%] rounded-lg bg-muted px-3 py-2 text-sm wrap-anywhere whitespace-pre-wrap"
          >
            {entry.text}
          </p>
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
          <p
            class={[
              'text-xs',
              entry.tone === 'error' ? 'text-destructive' : 'text-muted-foreground'
            ]}
          >
            {entry.text}
          </p>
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
