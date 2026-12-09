<script lang="ts">
  import ChevronRight from '@lucide/svelte/icons/chevron-right';
  import Folder from '@lucide/svelte/icons/folder';
  import FolderOpen from '@lucide/svelte/icons/folder-open';
  import Plus from '@lucide/svelte/icons/plus';
  import Search from '@lucide/svelte/icons/search';
  import Ellipsis from '@lucide/svelte/icons/ellipsis';
  import * as AlertDialog from '#lib/components/ui/alert-dialog/index.js';
  import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.js';
  import type { Snippet } from 'svelte';
  import type { Project } from '#lib/bindings.js';

  let {
    projects,
    query = $bindable(''),
    current,
    projectSelected,
    folded,
    sessions,
    onSelect,
    onToggle,
    onNewSession,
    onAdd,
    onRemove
  }: {
    projects: Project[];
    query?: string;
    current: string | null;
    projectSelected: boolean;
    folded: (path: string) => boolean;
    sessions: Snippet<[string]>;
    onSelect: (path: string) => void;
    onToggle: (path: string) => void;
    onNewSession: (path: string) => void;
    onAdd: () => void;
    onRemove: (path: string) => void;
  } = $props();

  let removing = $state<Project | null>(null);
  let confirming = $state(false);
</script>

<nav class="flex h-full flex-col gap-1 p-2 text-[13px]">
  <label class="mx-1 mb-1 flex items-center gap-1.5 rounded border border-border px-2 py-1 text-xs">
    <Search class="size-3 shrink-0 text-muted-foreground" />
    <input
      class="min-w-0 flex-1 border-0 bg-transparent p-0 outline-none"
      type="search"
      aria-label="Search sessions"
      placeholder="Search sessions"
      bind:value={query}
    />
  </label>
  <h2 class="mx-2 mt-1 mb-0.5 text-[10px] text-muted-foreground uppercase">Projects</h2>
  <ul class="flex flex-1 flex-col overflow-y-auto">
    {#each projects as project (project.path)}
      <li
        class={[
          'group flex items-center rounded border-l-2 border-transparent',
          project.path === current && projectSelected && 'border-l-primary bg-muted'
        ]}
      >
        <button
          class="border-0 bg-transparent py-0.5 pr-0 pl-1 text-muted-foreground hover:text-foreground"
          title={folded(project.path)
            ? `Show the sessions of ${project.name}`
            : `Hide the sessions of ${project.name}`}
          aria-expanded={!folded(project.path)}
          onclick={() => onToggle(project.path)}
        >
          <ChevronRight
            class={['size-3 transition-transform', !folded(project.path) && 'rotate-90']}
          />
        </button>
        <button
          class="flex min-w-0 flex-1 items-center gap-2 border-0 bg-transparent py-0.5 pr-2 pl-1 text-left"
          title={project.path}
          onclick={() => onSelect(project.path)}
        >
          {#if project.path === current && !folded(project.path)}
            <FolderOpen class="size-3.5 shrink-0 text-muted-foreground" />
          {:else}
            <Folder class="size-3.5 shrink-0 text-muted-foreground" />
          {/if}
          <span class="truncate">{project.name}</span>
        </button>
        <button
          class="invisible border-0 bg-transparent p-1 text-muted-foreground group-hover:visible group-has-[:focus-visible]:visible"
          title="Start a new session in {project.name}"
          onclick={() => onNewSession(project.path)}
        >
          <Plus class="size-3.5" />
        </button>
        <DropdownMenu.Root>
          <DropdownMenu.Trigger
            class="invisible border-0 bg-transparent p-1 text-muted-foreground group-hover:visible group-has-[:focus-visible]:visible data-[state=open]:visible"
            title="More actions for {project.name}"
          >
            <Ellipsis class="size-3.5" />
          </DropdownMenu.Trigger>
          <DropdownMenu.Content align="start" class="text-xs">
            <DropdownMenu.Item
              onSelect={() => {
                removing = project;
                confirming = true;
              }}
            >
              Remove from Julka…
            </DropdownMenu.Item>
          </DropdownMenu.Content>
        </DropdownMenu.Root>
      </li>
      {#if !folded(project.path)}
        <li>{@render sessions(project.path)}</li>
      {/if}
    {/each}
  </ul>
  <button class="mt-2" onclick={onAdd}>+ Project</button>
</nav>

<AlertDialog.Root bind:open={confirming}>
  <AlertDialog.Content>
    <AlertDialog.Header>
      <AlertDialog.Title>Remove {removing?.name} from Julka?</AlertDialog.Title>
      <AlertDialog.Description>
        Its running sessions are stopped. The folder and Claude's history stay on your disk.
      </AlertDialog.Description>
    </AlertDialog.Header>
    <AlertDialog.Footer>
      <AlertDialog.Cancel>Cancel</AlertDialog.Cancel>
      <AlertDialog.Action
        onclick={() => {
          if (removing) onRemove(removing.path);
          confirming = false;
        }}
      >
        Remove
      </AlertDialog.Action>
    </AlertDialog.Footer>
  </AlertDialog.Content>
</AlertDialog.Root>
