<script lang="ts">
  import type { Entry } from '#lib/sessions/conversation.js';
  import ArrowDown from '@lucide/svelte/icons/arrow-down';
  import { StickToBottom } from 'stick-to-bottom-svelte';
  import { Response } from '#lib/components/ai-elements/response/index.js';
  import PermissionCard from './PermissionCard.svelte';

  let {
    entries,
    onAllow,
    onDeny
  }: {
    entries: readonly Entry[];
    onAllow: (requestId: string) => void;
    onDeny: (requestId: string) => void;
  } = $props();

  let scrollElement = $state<HTMLElement>();
  let contentElement = $state<HTMLElement>();
  const stickToBottom = new StickToBottom({
    scrollElement: () => scrollElement,
    contentElement: () => contentElement
  });
</script>

<section class="feed" bind:this={scrollElement}>
  <div class="entries" bind:this={contentElement}>
    {#each entries as entry (entry.id)}
      {#if entry.kind === 'prompt'}
        <p class="prompt">{entry.text}</p>
      {:else if entry.kind === 'text'}
        <Response content={entry.text} class="text-sm" />
      {:else if entry.kind === 'tool'}
        <pre>{entry.name} {JSON.stringify(entry.input)}</pre>
      {:else if entry.kind === 'result'}
        <pre class={['result', { error: entry.isError }]}>{entry.output}</pre>
      {:else if entry.kind === 'permission'}
        <PermissionCard
          toolName={entry.toolName}
          input={entry.input}
          status={entry.status}
          onAllow={() => onAllow(entry.requestId)}
          onDeny={() => onDeny(entry.requestId)}
        />
      {:else}
        <p class={['notice', { error: entry.tone === 'error' }]}>{entry.text}</p>
      {/if}
    {/each}
  </div>
  {#if !stickToBottom.isAtBottom}
    <button
      class="to-bottom"
      title="Scroll to the latest message"
      onclick={() => stickToBottom.scrollToBottom('instant')}
    >
      <ArrowDown class="size-4" />
    </button>
  {/if}
</section>

<style>
  .feed {
    position: relative;
    flex: 1;
    overflow-y: auto;
  }

  .entries {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px;
  }

  .entries > :global(*) {
    flex-shrink: 0;
  }

  .to-bottom {
    position: sticky;
    bottom: 12px;
    left: 50%;
    display: flex;
    padding: 6px;
    border-radius: 9999px;
    transform: translateX(-50%);
  }

  .prompt {
    color: #7fb4ff;
  }

  .result {
    max-height: 160px;
    color: #aaa;
  }

  .notice {
    color: #999;
  }

  .error {
    color: #ff7b72;
  }
</style>
