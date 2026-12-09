<script lang="ts">
  import type { Session } from '#lib/sessions/session.svelte.js';
  import ConversationFeed from './ConversationFeed.svelte';
  import PromptForm from './PromptForm.svelte';
  import SessionToolbar from './SessionToolbar.svelte';

  let {
    session,
    name,
    displayPath,
    starting,
    onRestart
  }: {
    session: Session;
    name: string;
    displayPath: string;
    starting: boolean;
    onRestart: () => void;
  } = $props();

  const running = $derived(session.conversation.outcome === 'running');
</script>

<div class="session">
  <SessionToolbar
    {name}
    {displayPath}
    status={session.status}
    {running}
    {starting}
    model={session.conversation.model}
    models={session.conversation.models}
    onChooseModel={(model: string) => session.chooseModel(model)}
    onStop={() => session.stop()}
    {onRestart}
  />
  {#if session.failure}
    <p class="failure">{session.failure}</p>
  {/if}
  <ConversationFeed
    entries={session.conversation.entries}
    onAllow={(requestId: string) => session.allow(requestId)}
    onDeny={(requestId: string) => session.deny(requestId)}
  />
  {#if running}
    <PromptForm bind:draft={session.draft} onSend={() => session.send()} />
  {/if}
</div>

<style>
  .session {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
  }

  .failure {
    padding: 0 12px;
    color: #ff7b72;
  }
</style>
