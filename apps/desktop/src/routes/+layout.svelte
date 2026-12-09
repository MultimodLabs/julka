<script lang="ts">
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

{#if startupFailure}
  <p class="failure">Julka could not start properly: {startupFailure}</p>
{/if}
{@render children()}

<style>
  :global(body) {
    margin: 0;
    font-family: system-ui, sans-serif;
    font-size: 14px;
    color: #e6e6e6;
    background: #1a1a1a;
  }

  :global(pre) {
    overflow-x: auto;
    padding: 6px 8px;
    margin: 4px 0;
    font-size: 12px;
    white-space: pre-wrap;
    background: #242424;
    border-radius: 4px;
  }

  :global(button) {
    padding: 4px 10px;
    color: inherit;
    background: #2d2d2d;
    border: 1px solid #444;
    border-radius: 4px;
  }

  :global(button:disabled) {
    opacity: 0.5;
  }

  .failure {
    padding: 0 12px;
    color: #ff7b72;
  }
</style>
