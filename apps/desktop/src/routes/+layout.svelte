<script lang="ts">
  import * as Alert from '#lib/components/ui/alert/index.js';
  import { onMount, type Snippet } from 'svelte';
  import {
    tauriBackend,
    tauriBrowser,
    tauriForgeLists,
    tauriFolders,
    tauriForges,
    tauriLifecycle,
    tauriProjects,
    tauriTasks,
    tauriTicketWorktrees
  } from '#lib/backend/tauri-backend.js';
  import QuitDialog from '#lib/components/QuitDialog.svelte';
  import { Quitting } from '#lib/sessions/quitting.svelte.js';
  import {
    provideBrowser,
    provideFolders,
    provideForges,
    provideLists,
    provideTasks,
    provideTicketLaunch,
    provideWorkspace
  } from '#lib/context.js';
  import { ProjectLists } from '#lib/forges/project-lists.svelte.js';
  import { TicketLaunch } from '#lib/forges/ticket-launch.svelte.js';
  import { ProjectForges } from '#lib/forges/project-forges.svelte.js';
  import { SessionRegistry } from '#lib/sessions/registry.svelte.js';
  import { Workspace } from '#lib/workspace/workspace.svelte.js';
  import './layout.css';

  let { children }: { children: Snippet } = $props();

  const registry = new SessionRegistry(tauriBackend);
  const workspace = new Workspace(registry, tauriProjects);
  provideWorkspace(workspace);
  provideFolders(tauriFolders);
  provideForges(new ProjectForges(tauriForges));
  const lists = new ProjectLists(tauriForgeLists);
  provideLists(lists);
  provideBrowser(tauriBrowser);
  provideTasks(tauriTasks);
  provideTicketLaunch(
    new TicketLaunch(
      tauriTicketWorktrees,
      (project, worktree) => workspace.openOrStartIn(project, worktree),
      (project) => workspace.refreshPast(project)
    )
  );
  const quitting = new Quitting(registry, tauriLifecycle);

  let startupFailure = $state<string | null>(null);

  function reportStartupFailure(error: unknown) {
    startupFailure = error instanceof Error ? error.message : String(error);
  }

  onMount(() => {
    tauriFolders
      .home()
      .then((home) => {
        workspace.home = home;
      })
      .catch(reportStartupFailure);
    const connected = registry.connect();
    connected
      .catch(reportStartupFailure)
      .then(() => workspace.load())
      .catch(reportStartupFailure);
    const listening = tauriLifecycle.onQuitRequested(() => void quitting.request());
    listening.catch(reportStartupFailure);
    return () => {
      void connected.then((disconnect) => disconnect());
      void listening.then((stop) => stop());
    };
  });
</script>

<div class="flex h-full flex-col">
  {#if startupFailure}
    <Alert.Root variant="destructive" class="m-3 w-auto">
      <Alert.Title>Julka could not start properly</Alert.Title>
      <Alert.Description>{startupFailure}</Alert.Description>
    </Alert.Root>
  {/if}
  <div class="min-h-0 flex-1">{@render children()}</div>
  <QuitDialog {quitting} />
</div>
