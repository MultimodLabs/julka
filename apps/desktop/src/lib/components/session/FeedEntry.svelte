<script lang="ts">
  import type { Entry } from '#lib/sessions/conversation.js';
  import type { Unfolded } from '#lib/sessions/unfolded.svelte.js';
  import { Response } from '#lib/components/ai-elements/response/index.js';
  import PermissionCard from './PermissionCard.svelte';
  import PromptMessage from './PromptMessage.svelte';
  import ToolCall from './ToolCall.svelte';

  let {
    entry,
    unfolded,
    onAllow,
    onDeny
  }: {
    entry: Entry;
    unfolded: Unfolded;
    onAllow: (requestId: string) => void;
    onDeny: (requestId: string) => void;
  } = $props();
</script>

{#if entry.kind === 'prompt'}
  <PromptMessage text={entry.text} interrupted={entry.interrupted} pastes={entry.pastes} />
{:else if entry.kind === 'text'}
  <Response content={entry.text} class="text-sm" />
{:else if entry.kind === 'tool'}
  {@const key = `tool:${entry.id}`}
  <ToolCall
    open={unfolded.isOpen(key, entry.permission?.status === 'pending')}
    onToggle={(open: boolean) => unfolded.set(key, open)}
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
  <p class={['text-xs', entry.tone === 'error' ? 'text-destructive' : 'text-muted-foreground']}>
    {entry.text}
  </p>
{/if}
