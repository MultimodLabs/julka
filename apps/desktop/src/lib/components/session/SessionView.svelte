<script lang="ts">
  import * as Alert from '#lib/components/ui/alert/index.js';
  import type { Session } from '#lib/sessions/session.svelte.js';
  import ConversationFeed from './ConversationFeed.svelte';
  import PromptForm from './PromptForm.svelte';

  let { session }: { session: Session } = $props();

  const running = $derived(session.conversation.outcome === 'running');
</script>

<div class="flex min-h-0 flex-1 flex-col">
  {#if session.failure}
    <Alert.Root variant="destructive" class="mx-3 mt-2 w-auto">
      <Alert.Description>{session.failure}</Alert.Description>
    </Alert.Root>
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
