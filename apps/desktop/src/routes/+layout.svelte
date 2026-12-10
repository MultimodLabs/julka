<script lang="ts">
  import * as Alert from '#lib/components/ui/alert/index.js';
  import { onMount, type Snippet } from 'svelte';
  import { tauriBackend, tauriFolders, tauriProjects } from '#lib/backend/tauri-backend.js';
  import { provideFolders, provideWorkspace } from '#lib/context.js';
  import { SessionRegistry } from '#lib/sessions/registry.svelte.js';
  import { Workspace } from '#lib/workspace/workspace.svelte.js';
  import './layout.css';

  let { children }: { children: Snippet } = $props();

  const registry = new SessionRegistry(tauriBackend);
  const workspace = new Workspace(registry, tauriProjects);
  provideWorkspace(workspace);
  provideFolders(tauriFolders);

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
    workspace.load().catch(reportStartupFailure);
    const connected = registry.connect();
    connected.catch(reportStartupFailure);
    return () => void connected.then((disconnect) => disconnect());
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
</div>
