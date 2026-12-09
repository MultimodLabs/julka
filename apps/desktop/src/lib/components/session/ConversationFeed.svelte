<script lang="ts">
  import type { Entry } from '#lib/sessions/conversation.js';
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
</script>

<section class="feed">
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
</section>

<style>
  .feed {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 10px;
    overflow-y: auto;
    padding: 12px;
  }

  .feed > :global(*) {
    flex-shrink: 0;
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
