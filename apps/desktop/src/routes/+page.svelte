<script lang="ts">
  import ProjectList from '#lib/components/projects/ProjectList.svelte';
  import ProjectView from '#lib/components/projects/ProjectView.svelte';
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
</script>

<div class="app">
  <ProjectList
    projects={workspace.projects}
    selected={workspace.current?.path ?? null}
    statusOf={(path: string) => workspace.sessionOf(path)?.status ?? null}
    onSelect={(path: string) => workspace.select(path)}
    onAdd={addProject}
    onRemove={removeProject}
  />
  <main>
    {#if failure}
      <p class="failure">{failure}</p>
    {/if}
    {#if workspace.current}
      {#key workspace.current.path}
        <ProjectView
          project={workspace.current}
          displayPath={workspace.displayPath(workspace.current.path)}
          session={workspace.sessionOf(workspace.current.path)}
          pastSessions={() => workspace.pastSessions()}
          onStart={async (resume: string | null) => {
            await workspace.startClaude(resume);
          }}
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
