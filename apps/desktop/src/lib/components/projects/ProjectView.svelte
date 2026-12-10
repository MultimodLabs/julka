<script lang="ts">
  import { Button } from '#lib/components/ui/button/index.js';
  import SessionIcon from '#lib/components/SessionIcon.svelte';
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
    <p class="failure">{failure}</p>
  {/if}
{:else}
  <div class="empty">
    <p>{project.name}</p>
    {#if launching || starting}
      <p class="starting"><SessionIcon status="starting" /> Starting Claude…</p>
    {:else}
      <Button size="sm" onclick={start}>Start Claude</Button>
    {/if}
    {#if failure && !launching}
      <p class="failure">{failure}</p>
    {/if}
  </div>
{/if}

<style>
  .empty {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 8px;
    align-items: center;
    justify-content: center;
    color: #999;
  }

  .failure {
    color: #ff7b72;
  }

  .starting {
    display: flex;
    gap: 8px;
    align-items: center;
  }
</style>
