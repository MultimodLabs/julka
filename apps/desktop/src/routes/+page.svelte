<script lang="ts">
  import ProjectList from '#lib/components/projects/ProjectList.svelte';
  import ProjectSessions from '#lib/components/projects/ProjectSessions.svelte';
  import ProjectView from '#lib/components/projects/ProjectView.svelte';
  import type { SessionId } from '#lib/bindings.js';
  import { useFolders, useWorkspace } from '#lib/context.js';
  import { summaryOf } from '#lib/sessions/status.js';

  const workspace = useWorkspace();
  const folders = useFolders();

  let failure = $state<string | null>(null);

  async function attempt(action: () => Promise<void>) {
    failure = null;
    try {
      await action();
    } catch (error) {
      failure = error instanceof Error ? error.message : String(error);
    }
  }

  function addProject() {
    return attempt(async () => {
      const folder = await folders.pick();
      if (folder !== null) {
        await workspace.addProject(folder);
      }
    });
  }

  function removeProject(path: string) {
    return attempt(() => workspace.removeProject(path));
  }

  function startSession(resume: string | null) {
    return attempt(async () => {
      await workspace.startClaude(resume);
    });
  }

  function closeSession(session: SessionId) {
    return attempt(() => workspace.closeSession(session));
  }
</script>

<div class="app">
  <ProjectList
    projects={workspace.projects}
    selected={workspace.current?.path ?? null}
    statusOf={(path: string) =>
      summaryOf(workspace.sessionsOf(path).map((session) => session.status))}
    onSelect={(path: string) => workspace.select(path)}
    onNewSession={() => startSession(null)}
    onAdd={addProject}
    onRemove={removeProject}
  >
    {#snippet sessions()}
      {#if workspace.current}
        <ProjectSessions
          sessions={workspace.sessionsOf(workspace.current.path)}
          past={workspace.pastSessionsOf(workspace.current.path)}
          pastFailure={workspace.pastFailureOf(workspace.current.path)}
          current={workspace.currentSession?.id ?? null}
          onOpen={(session: SessionId) => workspace.openSession(session)}
          onClose={closeSession}
          onResume={(session: string) => startSession(session)}
        />
      {/if}
    {/snippet}
  </ProjectList>
  <main>
    {#if failure}
      <p class="failure">{failure}</p>
    {/if}
    {#if workspace.current}
      {#key workspace.currentSession?.id ?? workspace.current.path}
        <ProjectView
          project={workspace.current}
          displayPath={workspace.displayPath(workspace.current.path)}
          session={workspace.currentSession}
          onStart={async () => {
            await workspace.startClaude();
          }}
          onRestart={(session: SessionId) =>
            attempt(async () => {
              await workspace.restart(session);
            })}
        />
      {/key}
    {:else}
      <p class="empty">Add a project to start.</p>
    {/if}
  </main>
</div>

<style>
  .app {
    display: flex;
    height: 100vh;
  }

  main {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
  }

  .empty {
    margin: auto;
    color: #999;
  }

  .failure {
    padding: 0 12px;
    color: #ff7b72;
  }
</style>
