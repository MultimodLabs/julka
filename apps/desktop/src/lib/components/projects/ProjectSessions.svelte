<script lang="ts">
  import X from '@lucide/svelte/icons/x';
  import StatusDot from '#lib/components/StatusDot.svelte';
  import type { PastSession, SessionId } from '#lib/bindings.js';
  import type { Session } from '#lib/sessions/session.svelte.js';

  let {
    sessions,
    past,
    pastFailure,
    current,
    onOpen,
    onClose,
    onResume
  }: {
    sessions: Session[];
    past: PastSession[] | null;
    pastFailure: string | null;
    current: SessionId | null;
    onOpen: (session: SessionId) => void;
    onClose: (session: SessionId) => void;
    onResume: (session: string) => void;
  } = $props();
</script>

<ul class="mb-1 ml-3 flex flex-col border-l border-border pl-1 text-xs">
  {#each sessions as session (session.id)}
    <li class={['group flex items-center rounded', session.id === current && 'bg-muted']}>
      <button
        class="flex min-w-0 flex-1 items-center gap-2 border-0 bg-transparent px-2 py-1 text-left"
        title={session.title}
        onclick={() => onOpen(session.id)}
      >
        <StatusDot status={session.status} />
        <span class="truncate">{session.title}</span>
      </button>
      <button
        class="invisible border-0 bg-transparent p-1 text-muted-foreground group-hover:visible"
        title="Close this session"
        onclick={() => onClose(session.id)}
      >
        <X class="size-3" />
      </button>
    </li>
  {/each}
  {#if pastFailure}
    <li class="px-2 py-1 text-red-400" title={pastFailure}>Past sessions unavailable</li>
  {:else if past === null}
    <li class="px-2 py-1 text-muted-foreground">Looking for past sessions…</li>
  {:else}
    {#each past as earlier (earlier.id)}
      <li>
        <button
          class="flex w-full items-center gap-2 border-0 bg-transparent px-2 py-1 text-left text-muted-foreground hover:text-foreground"
          title={earlier.updatedAt === null
            ? 'Resume this session'
            : `Resume this session from ${new Date(earlier.updatedAt).toLocaleString()}`}
          onclick={() => onResume(earlier.id)}
        >
          <span class="size-2 shrink-0"></span>
          <span class="truncate">{earlier.title ?? 'Untitled session'}</span>
        </button>
      </li>
    {/each}
  {/if}
</ul>
