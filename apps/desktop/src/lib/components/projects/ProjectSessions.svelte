<script lang="ts">
  import GitBranch from '@lucide/svelte/icons/git-branch';
  import LoaderCircle from '@lucide/svelte/icons/loader-circle';
  import X from '@lucide/svelte/icons/x';
  import SessionIcon from '#lib/components/SessionIcon.svelte';
  import type { SessionId } from '#lib/bindings.js';
  import type { SessionGroup, SessionRow } from '#lib/workspace/workspace.svelte.js';

  let {
    groups,
    loadsPast,
    pastLoaded,
    pastFailure,
    selectedSession,
    selectedPast,
    resumingPast,
    pastFailed,
    onOpen,
    onClose,
    onOpenPast
  }: {
    groups: SessionGroup[];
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
  } = $props();

  const rowStyle = 'group flex items-center rounded border-l-2 border-transparent';
  const selectedRow = 'border-l-primary bg-muted';
</script>

{#snippet sessionRow(row: SessionRow)}
  {#if row.kind === 'open'}
    {@const session = row.session}
    <li class={[rowStyle, session.id === selectedSession && selectedRow]}>
      <button
        class="flex min-w-0 flex-1 items-center gap-2 border-0 bg-transparent px-2 py-1 text-left"
        title={session.title}
        onclick={() => onOpen(session.id)}
      >
        <SessionIcon status={session.status} />
        <span class="truncate">{session.title}</span>
      </button>
      <button
        class="invisible border-0 bg-transparent p-1 text-muted-foreground group-hover:visible group-has-[:focus-visible]:visible"
        title="Close this session"
        onclick={() => onClose(session.id)}
      >
        <X class="size-3" />
      </button>
    </li>
  {:else}
    {@const earlier = row.past}
    <li class={[rowStyle, earlier.id === selectedPast && selectedRow]}>
      <button
        class="flex min-w-0 flex-1 items-center gap-2 border-0 bg-transparent px-2 py-1 text-left text-muted-foreground hover:text-foreground"
        title={earlier.updatedAt === null
          ? (earlier.title ?? 'Untitled session')
          : `${earlier.title ?? 'Untitled session'} · ${new Date(earlier.updatedAt).toLocaleString()}`}
        onclick={() => onOpenPast(earlier.id)}
      >
        <SessionIcon
          status={resumingPast(earlier.id)
            ? 'starting'
            : pastFailed(earlier.id)
              ? 'failed'
              : 'past'}
        />
        <span class="truncate">{earlier.title ?? 'Untitled session'}</span>
      </button>
    </li>
  {/if}
{/snippet}

<ul class="mb-1 ml-3 flex flex-col text-xs">
  {#each groups as group (group.folder ?? '')}
    {#if group.folder === null}
      {#each group.rows as row (row.kind === 'open' ? `open-${row.session.id}` : `past-${row.past.id}`)}
        {@render sessionRow(row)}
      {/each}
    {:else}
      <li
        class="mt-1 flex min-w-0 items-center gap-1.5 px-2 py-0.5 text-[11px] text-muted-foreground"
        title={group.head === null ? group.folder : `${group.folder} · ${group.head}`}
      >
        <GitBranch class="size-3 shrink-0" />
        <span class="shrink-0 font-medium">{group.name}</span>
        {#if group.head !== null}
          <span class="truncate opacity-70">{group.head}</span>
        {/if}
      </li>
      <li>
        <ul class="ml-3 flex flex-col">
          {#each group.rows as row (row.kind === 'open' ? `open-${row.session.id}` : `past-${row.past.id}`)}
            {@render sessionRow(row)}
          {/each}
        </ul>
      </li>
    {/if}
  {/each}
  {#if loadsPast}
    {#if pastFailure}
      <li class="px-2 py-1 text-red-400" title={pastFailure}>Past sessions unavailable</li>
    {:else if !pastLoaded}
      <li class="flex items-center gap-2 px-2 py-1 text-muted-foreground">
        <LoaderCircle class="size-3.5 shrink-0 animate-spin" />
        Looking for past sessions…
      </li>
    {/if}
  {/if}
</ul>
