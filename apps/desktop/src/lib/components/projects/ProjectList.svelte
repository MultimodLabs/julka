<script lang="ts">
  import { Button } from '#lib/components/ui/button/index.js';
  import ChevronRight from '@lucide/svelte/icons/chevron-right';
  import Folder from '@lucide/svelte/icons/folder';
  import FolderOpen from '@lucide/svelte/icons/folder-open';
  import Plus from '@lucide/svelte/icons/plus';
  import Search from '@lucide/svelte/icons/search';
  import Ellipsis from '@lucide/svelte/icons/ellipsis';
  import * as AlertDialog from '#lib/components/ui/alert-dialog/index.js';
  import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.js';
  import * as Sidebar from '#lib/components/ui/sidebar/index.js';
  import type { Snippet } from 'svelte';
  import type { Project } from '#lib/bindings.js';
  import type { SessionStatus } from '#lib/sessions/status.js';
  import SessionIcon from '#lib/components/SessionIcon.svelte';

  let {
    projects,
    query = $bindable(''),
    current,
    projectSelected,
    folded,
    expandable,
    statusOf,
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
    expandable: (path: string) => boolean;
    statusOf: (path: string) => SessionStatus | null;
    sessions: Snippet<[string]>;
    onSelect: (path: string) => void;
    onToggle: (path: string) => void;
    onNewSession: (path: string) => void;
    onAdd: () => void;
    onRemove: (path: string) => void;
  } = $props();

  const rowAction =
    "absolute top-1 z-10 size-5 text-muted-foreground hover:bg-sidebar-accent hover:text-sidebar-accent-foreground dark:hover:bg-sidebar-accent [&_svg:not([class*='size-'])]:size-3.5";
  const hiddenUntilHover =
    'opacity-0 group-hover/project:opacity-100 group-focus-within/project:opacity-100';

  let removing = $state<Project | null>(null);
  let confirming = $state(false);
</script>

<nav class="h-full" aria-label="Projects">
  <Sidebar.Provider class="h-full min-h-0">
    <Sidebar.Root collapsible="none" class="w-full">
      <Sidebar.Header>
        <div class="relative">
          <Search
            class="pointer-events-none absolute top-1/2 left-2 size-3.5 -translate-y-1/2 text-muted-foreground"
          />
          <Sidebar.Input
            class="h-7 pl-7 text-sm md:text-sm"
            type="search"
            aria-label="Search sessions"
            placeholder="Search sessions"
            bind:value={query}
          />
        </div>
      </Sidebar.Header>
      <Sidebar.Content>
        <Sidebar.Group>
          <Sidebar.GroupLabel>Projects</Sidebar.GroupLabel>
          <Sidebar.Menu>
            {#each projects as project (project.path)}
              {@const open = expandable(project.path) && !folded(project.path)}
              {@const status = open ? null : statusOf(project.path)}
              <Sidebar.MenuItem>
                <div class="group/project relative">
                  {#if expandable(project.path)}
                    <Button
                      variant="ghost"
                      size="icon-xs"
                      class={[rowAction, 'left-1 opacity-100']}
                      title={open
                        ? `Hide the sessions of ${project.name}`
                        : `Show the sessions of ${project.name}`}
                      aria-expanded={open}
                      onclick={() => onToggle(project.path)}
                    >
                      <ChevronRight class={['transition-transform', open && 'rotate-90']} />
                    </Button>
                  {/if}
                  <Sidebar.MenuButton
                    size="sm"
                    class="pl-7 text-sm group-focus-within/project:pr-14 group-hover/project:pr-14 group-has-data-[sidebar=menu-action]/menu-item:pr-2"
                    isActive={project.path === current && projectSelected}
                    title={project.path}
                    onclick={() => onSelect(project.path)}
                  >
                    {#if open}
                      <FolderOpen />
                    {:else}
                      <Folder />
                    {/if}
                    <span>{project.name}</span>
                    {#if status}
                      <span class="ml-auto"><SessionIcon {status} /></span>
                    {/if}
                  </Sidebar.MenuButton>
                  <Button
                    variant="ghost"
                    size="icon-xs"
                    class={[rowAction, 'right-7', hiddenUntilHover]}
                    title="Start a new session in {project.name}"
                    onclick={() => onNewSession(project.path)}
                  >
                    <Plus />
                  </Button>
                  <DropdownMenu.Root>
                    <DropdownMenu.Trigger>
                      {#snippet child({ props })}
                        <Button
                          {...props}
                          variant="ghost"
                          size="icon-xs"
                          class={[
                            rowAction,
                            'right-1',
                            hiddenUntilHover,
                            'data-[state=open]:opacity-100'
                          ]}
                          title="More actions for {project.name}"
                        >
                          <Ellipsis />
                        </Button>
                      {/snippet}
                    </DropdownMenu.Trigger>
                    <DropdownMenu.Content side="right" align="start" class="text-xs">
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
                </div>
                {#if open}
                  {@render sessions(project.path)}
                {/if}
              </Sidebar.MenuItem>
            {/each}
          </Sidebar.Menu>
        </Sidebar.Group>
      </Sidebar.Content>
      <Sidebar.Footer>
        <Sidebar.Menu>
          <Sidebar.MenuItem>
            <Sidebar.MenuButton size="sm" class="text-sm" onclick={onAdd}>
              <Plus />
              <span>Add a project</span>
            </Sidebar.MenuButton>
          </Sidebar.MenuItem>
        </Sidebar.Menu>
      </Sidebar.Footer>
    </Sidebar.Root>
  </Sidebar.Provider>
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
