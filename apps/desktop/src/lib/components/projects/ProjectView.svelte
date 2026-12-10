<script lang="ts">
  import * as Alert from '#lib/components/ui/alert/index.js';
  import * as Empty from '#lib/components/ui/empty/index.js';
  import { Spinner } from '#lib/components/ui/spinner/index.js';
  import { Button } from '#lib/components/ui/button/index.js';
  import SessionView from '#lib/components/session/SessionView.svelte';
  import type { Session } from '#lib/sessions/session.svelte.js';
  import type { Project, SessionId } from '#lib/bindings.js';

  let {
    project,
    displayPath,
    session,
    launching,
    onStart,
    onRestart
  }: {
    project: Project;
    displayPath: string;
    session: Session | null;
    launching: boolean;
    onStart: () => Promise<void>;
    onRestart: (session: SessionId) => void;
  } = $props();

  let starting = $state(false);
  let failure = $state<string | null>(null);

  async function start() {
    starting = true;
    failure = null;
    try {
      await onStart();
    } catch (error) {
      failure = error instanceof Error ? error.message : String(error);
    } finally {
      starting = false;
    }
  }
</script>

{#if session}
  <SessionView
    {session}
    name={project.name}
    {displayPath}
    onRestart={() => onRestart(session.id)}
    {starting}
  />
  {#if failure}
    <Alert.Root variant="destructive" class="mx-3 mb-2 w-auto">
      <Alert.Description>{failure}</Alert.Description>
    </Alert.Root>
  {/if}
{:else}
  <Empty.Root>
    <Empty.Header>
      <Empty.Title>{project.name}</Empty.Title>
      <Empty.Description>{displayPath}</Empty.Description>
    </Empty.Header>
    <Empty.Content>
      {#if launching || starting}
        <p class="flex items-center gap-2 text-sm text-muted-foreground">
          <Spinner /> Starting Claude…
        </p>
      {:else}
        <Button size="sm" onclick={start}>Start Claude</Button>
      {/if}
      {#if failure && !launching}
        <Alert.Root variant="destructive">
          <Alert.Description>{failure}</Alert.Description>
        </Alert.Root>
      {/if}
    </Empty.Content>
  </Empty.Root>
{/if}
