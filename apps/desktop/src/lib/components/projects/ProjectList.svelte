<script lang="ts">
  import Folder from '@lucide/svelte/icons/folder';
  import FolderOpen from '@lucide/svelte/icons/folder-open';
  import Plus from '@lucide/svelte/icons/plus';
  import X from '@lucide/svelte/icons/x';
  import type { Snippet } from 'svelte';
  import type { Project } from '#lib/bindings.js';

  let {
    projects,
    current,
    projectSelected,
    sessions,
    onSelect,
    onNewSession,
    onAdd,
    onRemove
  }: {
    projects: Project[];
    current: string | null;
    projectSelected: boolean;
    sessions: Snippet<[string]>;
    onSelect: (path: string) => void;
    onNewSession: (path: string) => void;
    onAdd: () => void;
    onRemove: (path: string) => void;
  } = $props();
</script>

<nav class="flex w-56 shrink-0 flex-col gap-1 border-r border-border p-2 text-sm">
  <h2 class="mx-2 mt-1 mb-1 text-[11px] text-muted-foreground uppercase">Projects</h2>
  <ul class="flex flex-1 flex-col overflow-y-auto">
    {#each projects as project (project.path)}
      <li
        class={[
          'group flex items-center rounded border-l-2 border-transparent',
          project.path === current && projectSelected && 'border-l-primary bg-muted'
        ]}
      >
        <button
          class="flex min-w-0 flex-1 items-center gap-2 border-0 bg-transparent px-2 py-1 text-left"
          title={project.path}
          onclick={() => onSelect(project.path)}
        >
          {#if project.path === current}
            <FolderOpen class="size-3.5 shrink-0 text-muted-foreground" />
          {:else}
            <Folder class="size-3.5 shrink-0 text-muted-foreground" />
          {/if}
          <span class="truncate">{project.name}</span>
        </button>
        <button
          class="invisible border-0 bg-transparent p-1 text-muted-foreground group-focus-within:visible group-hover:visible"
          title="Start a new session in {project.name}"
          onclick={() => onNewSession(project.path)}
        >
          <Plus class="size-3.5" />
        </button>
        <button
          class="invisible border-0 bg-transparent p-1 text-muted-foreground group-focus-within:visible group-hover:visible"
          title="Remove {project.name} from Julka"
          onclick={() => onRemove(project.path)}
        >
          <X class="size-3.5" />
        </button>
      </li>
      <li>{@render sessions(project.path)}</li>
    {/each}
  </ul>
  <button class="mt-2" onclick={onAdd}>+ Project</button>
</nav>
