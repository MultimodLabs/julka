<script lang="ts">
  import { Button } from '#lib/components/ui/button/index.js';
  import ChevronRight from '@lucide/svelte/icons/chevron-right';
  import GitBranch from '@lucide/svelte/icons/git-branch';
  import { Folding, holdsSelection } from '#lib/workspace/folding.svelte.js';
  import { rowTitle } from '#lib/workspace/search.js';
  import LoaderCircle from '@lucide/svelte/icons/loader-circle';
  import Plus from '@lucide/svelte/icons/plus';
  import Trash from '@lucide/svelte/icons/trash-2';
  import * as AlertDialog from '#lib/components/ui/alert-dialog/index.js';
  import X from '@lucide/svelte/icons/x';
  import SessionIcon from '#lib/components/SessionIcon.svelte';
  import * as Sidebar from '#lib/components/ui/sidebar/index.js';
  import type { SessionId } from '#lib/bindings.js';
  import type { SessionGroup, SessionRow } from '#lib/workspace/sidebar.js';
  import type { TicketLabel } from '#lib/bindings.js';
  import { readableTitle, shownTitle } from '#lib/forges/ticket-work.js';
  import { liveStatus, partitionGroups } from '#lib/workspace/activity.js';

  let {
    groups,
    searching,
    loadsPast,
    pastLoaded,
    pastFailure,
    selectedSession,
    selectedPast,
    resumingPast,
    pastFailed,
    onOpen,
    onClose,
    onOpenPast,
    onOpenWorktree,
    onNewSessionIn,
    onRemoveWorktree
  }: {
    groups: SessionGroup[];
    searching: boolean;
    loadsPast: boolean;
    pastLoaded: boolean;
    pastFailure: string | null;
    selectedSession: SessionId | null;
    selectedPast: string | null;
    resumingPast: (session: string) => boolean;
    pastFailed: (session: string) => boolean;
    onOpen: (session: SessionId) => void;
    onClose: (session: SessionId) => void;
    onOpenPast: (session: string) => void;
    onOpenWorktree: (folder: string) => void;
    onNewSessionIn: (folder: string) => void;
    onRemoveWorktree: (folder: string) => void;
  } = $props();

  const hoverAction =
    "absolute top-1 right-1 size-5 text-muted-foreground opacity-0 focus-visible:opacity-100 hover:bg-sidebar-accent hover:text-sidebar-accent-foreground dark:hover:bg-sidebar-accent [&_svg:not([class*='size-'])]:size-3.5";
  const folding = new Folding();
  let othersOpen = $state(false);
  let removing = $state<SessionGroup | null>(null);
  let confirming = $state(false);
  const context = $derived({ searching, selectedSession, selectedPast });

  function rowKey(row: SessionRow): string {
    if (row.kind === 'starting') return `starting-${row.start}`;
    return row.kind === 'open' ? `open-${row.session.id}` : `past-${row.past.id}`;
  }
</script>

{#snippet sessionRow(row: SessionRow, ticket: TicketLabel | null = null)}
  <Sidebar.MenuSubItem>
    {#if row.kind === 'open'}
      {@const session = row.session}
      <div class="group/session relative">
        <Sidebar.MenuSubButton
          size="md"
          class="w-full group-focus-within/session:pr-7 group-hover/session:pr-7"
          isActive={session.id === selectedSession}
        >
          {#snippet child({ props })}
            <button {...props} title={session.title} onclick={() => onOpen(session.id)}>
              <SessionIcon status={session.status} />
              <span>{shownTitle(session.title, ticket)}</span>
            </button>
          {/snippet}
        </Sidebar.MenuSubButton>
        <Button
          variant="ghost"
          size="icon-xs"
          class={[
            hoverAction,
            'group-focus-within/session:opacity-100 group-hover/session:opacity-100'
          ]}
          title="Close this session"
          onclick={() => onClose(session.id)}
        >
          <X />
        </Button>
      </div>
    {:else if row.kind === 'starting'}
      <Sidebar.MenuSubButton size="md" aria-disabled="true" class="w-full text-muted-foreground">
        {#snippet child({ props })}
          <span {...props}>
            <SessionIcon status="starting" />
            <span>{shownTitle(rowTitle(row), ticket)}</span>
          </span>
        {/snippet}
      </Sidebar.MenuSubButton>
    {:else}
      {@const earlier = row.past}
      <Sidebar.MenuSubButton
        size="md"
        isActive={earlier.id === selectedPast}
        class="w-full text-muted-foreground"
      >
        {#snippet child({ props })}
          <button
            {...props}
            title={earlier.updatedAt === null
              ? rowTitle(row)
              : `${rowTitle(row)} · ${new Date(earlier.updatedAt).toLocaleString()}`}
            onclick={() => onOpenPast(earlier.id)}
          >
            <SessionIcon
              status={resumingPast(earlier.id)
                ? 'starting'
                : pastFailed(earlier.id)
                  ? 'failed'
                  : 'past'}
            />
            <span>{shownTitle(rowTitle(row), ticket)}</span>
          </button>
        {/snippet}
      </Sidebar.MenuSubButton>
    {/if}
  </Sidebar.MenuSubItem>
{/snippet}

{#snippet groupBlock(group: SessionGroup)}
  {#if group.folder === null}
    {#each group.rows as row (rowKey(row))}
      {@render sessionRow(row)}
    {/each}
  {:else}
    {@const open = folding.isUnfolded(group, context)}
    {@const folder = group.folder}
    {@const status = liveStatus(group)}
    <Sidebar.MenuSubItem>
      <div class="group/worktree relative">
        <Sidebar.MenuSubButton
          size="md"
          class={[
            'w-full pl-7',
            group.head !== null && 'group-focus-within/worktree:pr-14 group-hover/worktree:pr-14'
          ]}
        >
          {#snippet child({ props })}
            <button
              {...props}
              title={group.head === null ? folder : `${folder} · ${group.head}`}
              disabled={searching}
              onclick={() => onOpenWorktree(folder)}
            >
              {#if status}
                <SessionIcon {status} />
              {:else}
                <GitBranch />
              {/if}
              {#if group.ticket}
                <span class="shrink-0 text-muted-foreground">#{group.ticket.number}</span>
                <span class="truncate">{readableTitle(group.ticket.title ?? group.name)}</span>
              {:else}
                <span class="shrink-0">{group.name}</span>
                {#if group.head !== null}
                  <span class="text-muted-foreground">{group.head}</span>
                {/if}
              {/if}
            </button>
          {/snippet}
        </Sidebar.MenuSubButton>
        <Button
          variant="ghost"
          size="icon-xs"
          class="absolute top-1 left-1 size-5 text-muted-foreground"
          aria-expanded={open}
          title={open ? 'Hide the sessions' : 'Show the sessions'}
          disabled={searching}
          onclick={() => folding.toggle(group, context)}
        >
          <ChevronRight class={['transition-transform', open && 'rotate-90']} />
        </Button>
        {#if group.head !== null}
          <Button
            variant="ghost"
            size="icon-xs"
            class={[
              hoverAction,
              'right-7 group-focus-within/worktree:opacity-100 group-hover/worktree:opacity-100'
            ]}
            title="Remove the worktree {group.name}"
            onclick={() => {
              removing = group;
              confirming = true;
            }}
          >
            <Trash />
          </Button>
          <Button
            variant="ghost"
            size="icon-xs"
            class={[
              hoverAction,
              'group-focus-within/worktree:opacity-100 group-hover/worktree:opacity-100'
            ]}
            title="Start a new session in {group.name}"
            onclick={() => {
              folding.reveal(group);
              onNewSessionIn(folder);
            }}
          >
            <Plus />
          </Button>
        {/if}
      </div>
      {#if open}
        <Sidebar.MenuSub class="mr-0 ml-2.5 pr-0 pl-1.5">
          {#each group.rows as row (rowKey(row))}
            {@render sessionRow(row, group.ticket)}
          {/each}
        </Sidebar.MenuSub>
      {/if}
    </Sidebar.MenuSubItem>
  {/if}
{/snippet}

<Sidebar.MenuSub class="mr-0 pr-0">
  {#if searching}
    {#each groups as group (group.folder ?? '')}
      {@render groupBlock(group)}
    {/each}
  {:else}
    {@const partition = partitionGroups(groups, (group) => holdsSelection(group, context))}
    {#each partition.active as group (group.folder ?? '')}
      {@render groupBlock(group)}
    {/each}
    {#if partition.others.length > 0}
      <Sidebar.MenuSubItem>
        <Sidebar.MenuSubButton size="md" class="w-full text-muted-foreground">
          {#snippet child({ props })}
            <button
              {...props}
              aria-expanded={othersOpen}
              onclick={() => (othersOpen = !othersOpen)}
            >
              <ChevronRight class={['transition-transform', othersOpen && 'rotate-90']} />
              <span>Others ({partition.others.length})</span>
            </button>
          {/snippet}
        </Sidebar.MenuSubButton>
      </Sidebar.MenuSubItem>
      {#if othersOpen}
        {#each partition.others as group (group.folder ?? '')}
          {@render groupBlock(group)}
        {/each}
      {/if}
    {/if}
  {/if}
  {#if loadsPast}
    {#if pastFailure}
      <Sidebar.MenuSubItem
        class="flex h-7 items-center px-2 text-xs text-red-400"
        title={pastFailure}
      >
        Past sessions unavailable
      </Sidebar.MenuSubItem>
    {:else if !pastLoaded}
      <Sidebar.MenuSubItem class="flex h-7 items-center gap-2 px-2 text-xs text-muted-foreground">
        <LoaderCircle class="size-3.5 shrink-0 animate-spin" />
        Looking for past sessions…
      </Sidebar.MenuSubItem>
    {/if}
  {/if}
</Sidebar.MenuSub>

<AlertDialog.Root bind:open={confirming}>
  <AlertDialog.Content>
    <AlertDialog.Header>
      <AlertDialog.Title>Remove the worktree {removing?.name}?</AlertDialog.Title>
      <AlertDialog.Description>
        Its folder is deleted and its running agents are stopped. Its branch and commits stay, so
        the work can be resumed. If it holds uncommitted changes, git refuses and nothing changes.
      </AlertDialog.Description>
    </AlertDialog.Header>
    <AlertDialog.Footer>
      <AlertDialog.Cancel>Cancel</AlertDialog.Cancel>
      <AlertDialog.Action
        onclick={() => {
          if (removing?.folder) onRemoveWorktree(removing.folder);
          confirming = false;
        }}
      >
        Remove
      </AlertDialog.Action>
    </AlertDialog.Footer>
  </AlertDialog.Content>
</AlertDialog.Root>
