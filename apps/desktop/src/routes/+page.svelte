<script lang="ts">
  import ProjectList from '#lib/components/projects/ProjectList.svelte';
  import ResumingView from '#lib/components/projects/ResumingView.svelte';
  import ProjectSessions from '#lib/components/projects/ProjectSessions.svelte';
  import ProjectView from '#lib/components/projects/ProjectView.svelte';
  import type { SessionId } from '#lib/bindings.js';
  import { useFolders, useWorkspace } from '#lib/context.js';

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

  function startSession() {
    return attempt(async () => {
      await workspace.startClaude();
    });
  }

  function closeSession(session: SessionId) {
    return attempt(() => workspace.closeSession(session));
  }
</script>

<div class="app">
  <ProjectList
    projects={workspace.projects}
    current={workspace.current?.path ?? null}
    projectSelected={workspace.currentSession === null && workspace.currentPast === null}
    onSelect={(path: string) => workspace.select(path)}
    onNewSession={(path: string) => {
      workspace.select(path);
      void startSession();
    }}
    onAdd={addProject}
    onRemove={removeProject}
  >
    {#snippet sessions(path: string)}
      <ProjectSessions
        groups={workspace.groupsOf(path)}
        loadsPast={path === workspace.current?.path}
        pastLoaded={workspace.hasLoadedPast(path)}
        pastFailure={workspace.pastFailureOf(path)}
        selectedSession={workspace.currentSession?.id ?? null}
        selectedPast={workspace.currentPast?.id ?? null}
        onOpen={(session: SessionId) => workspace.openSession(session)}
        onClose={closeSession}
        resumingPast={(session: string) => workspace.isResuming(session)}
        pastFailed={(session: string) => workspace.resumeFailureOf(session) !== null}
        onOpenPast={(session: string) => void workspace.openPast(path, session)}
      />
    {/snippet}
  </ProjectList>
  <main>
    {#if failure}
      <p class="failure">{failure}</p>
    {/if}
    {#if workspace.current && workspace.currentPast}
      {#key workspace.currentPast.id}
        <ResumingView
          past={workspace.currentPast}
          failure={workspace.resumeFailureOf(workspace.currentPast.id)}
          onRetry={() => {
            if (workspace.current && workspace.currentPast) {
              void workspace.openPast(workspace.current.path, workspace.currentPast.id);
            }
          }}
        />
      {/key}
    {:else if workspace.current}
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
