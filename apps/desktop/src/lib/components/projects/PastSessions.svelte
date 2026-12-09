<script lang="ts">
  import History from '@lucide/svelte/icons/history';
  import { onMount } from 'svelte';
  import type { PastSession } from '#lib/bindings.js';

  let {
    load,
    disabled,
    onResume
  }: {
    load: () => Promise<PastSession[]>;
    disabled: boolean;
    onResume: (session: string) => void;
  } = $props();

  let sessions = $state<PastSession[] | null>(null);
  let failure = $state<string | null>(null);

  onMount(() => {
    load()
      .then((listed) => {
        sessions = listed;
      })
      .catch((error: unknown) => {
        failure = error instanceof Error ? error.message : String(error);
      });
  });

  function when(updatedAt: string | null): string {
    return updatedAt === null ? '' : new Date(updatedAt).toLocaleString();
  }
</script>

<section class="w-full max-w-xl text-xs">
  <h2 class="mb-1 flex items-center gap-1.5 text-muted-foreground">
    <History class="size-3.5" />Past sessions
  </h2>
  {#if failure}
    <p class="text-red-400">{failure}</p>
  {:else if sessions === null}
    <p class="text-muted-foreground">Looking for past sessions…</p>
  {:else if sessions.length === 0}
    <p class="text-muted-foreground">No past session in this project.</p>
  {:else}
    <ul class="flex max-h-72 flex-col overflow-y-auto">
      {#each sessions as past (past.id)}
        <li>
          <button
            class="flex w-full items-center gap-2 rounded border-0 bg-transparent px-2 py-1 text-left hover:bg-muted/50"
            {disabled}
            onclick={() => onResume(past.id)}
          >
            <span class="truncate text-foreground">{past.title ?? 'Untitled session'}</span>
            <span class="ml-auto shrink-0 text-muted-foreground">{when(past.updatedAt)}</span>
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</section>
