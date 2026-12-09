<script lang="ts">
  import X from '@lucide/svelte/icons/x';
  import SessionIcon from '#lib/components/SessionIcon.svelte';
  import type { PastSession, SessionId } from '#lib/bindings.js';
  import type { Session } from '#lib/sessions/session.svelte.js';

  let {
    sessions,
    loadsPast,
    past,
    pastFailure,
    selectedSession,
    selectedPast,
    resumingPast,
    pastFailed,
    onOpen,
    onClose,
    onOpenPast
  }: {
    sessions: Session[];
    loadsPast: boolean;
    past: PastSession[] | null;
    pastFailure: string | null;
    selectedSession: SessionId | null;
    selectedPast: string | null;
    resumingPast: (session: string) => boolean;
    pastFailed: (session: string) => boolean;
    onOpen: (session: SessionId) => void;
    onClose: (session: SessionId) => void;
    onOpenPast: (session: string) => void;
  } = $props();

  const row = 'group flex items-center rounded border-l-2 border-transparent';
  const selectedRow = 'border-l-primary bg-muted';
</script>

<ul class="mb-1 ml-3 flex flex-col text-xs">
  {#each sessions as session (session.id)}
    <li class={[row, session.id === selectedSession && selectedRow]}>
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
  {/each}
  {#if loadsPast}
    {#if pastFailure}
      <li class="px-2 py-1 text-red-400" title={pastFailure}>Past sessions unavailable</li>
    {:else if past === null}
      <li class="px-2 py-1 text-muted-foreground">Looking for past sessions…</li>
    {:else}
      {#each past as earlier (earlier.id)}
        <li class={[row, earlier.id === selectedPast && selectedRow]}>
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
      {/each}
    {/if}
  {/if}
</ul>
