<script lang="ts">
  import * as Alert from '#lib/components/ui/alert/index.js';
  import { Shimmer } from '#lib/components/ai-elements/shimmer/index.js';
  import type { Session } from '#lib/sessions/session.svelte.js';
  import Composer from './Composer.svelte';
  import ConversationFeed from './ConversationFeed.svelte';

  let { session }: { session: Session } = $props();

  const running = $derived(session.conversation.outcome === 'running');
  const working = $derived(session.status === 'working');
</script>

<div class="flex min-h-0 flex-1 flex-col">
  {#if session.failure}
    <Alert.Root variant="destructive" class="mx-3 mt-2 w-auto">
      <Alert.Description>{session.failure}</Alert.Description>
    </Alert.Root>
  {/if}
  <ConversationFeed
    entries={session.conversation.entries}
    live={working}
    unfolded={session.unfolded}
    onAllow={(requestId: string) => session.allow(requestId)}
    onDeny={(requestId: string) => session.deny(requestId)}
  />
  {#if working}
    <Shimmer class="px-4 pb-2 text-sm">Claude is working…</Shimmer>
  {/if}
  {#if running}
    <Composer {session} />
  {/if}
</div>
