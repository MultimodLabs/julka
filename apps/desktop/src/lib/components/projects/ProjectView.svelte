<script lang="ts">
  import SessionView from '#lib/components/session/SessionView.svelte';
  import type { Session } from '#lib/sessions/session.svelte.js';
  import type { PastSession, Project } from '#lib/bindings.js';
  import PastSessions from './PastSessions.svelte';

  let {
    project,
    displayPath,
    session,
    pastSessions,
    onStart
  }: {
    project: Project;
    displayPath: string;
    session: Session | null;
    pastSessions: () => Promise<PastSession[]>;
    onStart: (resume: string | null) => Promise<void>;
  } = $props();

  let starting = $state(false);
  let failure = $state<string | null>(null);

  async function start(resume: string | null = null) {
    starting = true;
    failure = null;
    try {
      await onStart(resume);
    } catch (error) {
      failure = error instanceof Error ? error.message : String(error);
    } finally {
      starting = false;
    }
  }
</script>

{#if session}
  <SessionView {session} name={project.name} {displayPath} onRestart={() => start()} {starting} />
  {#if failure}
    <p class="failure">{failure}</p>
  {/if}
{:else}
  <div class="empty">
    <p>{project.name}</p>
    <button onclick={() => start()} disabled={starting}>Start Claude</button>
    {#if failure}
      <p class="failure">{failure}</p>
    {/if}
    <PastSessions
      load={pastSessions}
      disabled={starting}
      onResume={(resume: string) => start(resume)}
    />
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
</style>
