<script lang="ts">
  import ChevronRight from '@lucide/svelte/icons/chevron-right';
  import ClipboardPaste from '@lucide/svelte/icons/clipboard-paste';
  import * as Collapsible from '#lib/components/ui/collapsible/index.js';
  import type { Paste } from '#lib/bindings.js';
  import { linesOf } from '#lib/sessions/pastes.js';

  let {
    text,
    interrupted,
    pastes
  }: { text: string; interrupted: boolean; pastes: readonly Paste[] } = $props();
</script>

<div class="flex flex-col items-end gap-1">
  {#if interrupted}
    <p class="text-xs text-muted-foreground">Interrupted</p>
  {/if}
  {#if text !== ''}
    <p
      class="w-fit max-w-[80%] rounded-lg bg-muted px-3 py-2 text-sm wrap-anywhere whitespace-pre-wrap"
    >
      {text}
    </p>
  {/if}
  {#each pastes as paste, index (index)}
    <Collapsible.Root class="w-full max-w-[80%] rounded-lg border text-xs">
      <Collapsible.Trigger
        class="group/paste flex w-full items-center gap-2 px-3 py-2 text-muted-foreground hover:text-foreground"
      >
        <ClipboardPaste class="size-3.5 shrink-0" />
        <span class="truncate">Pasted text · {linesOf(paste)}</span>
        <ChevronRight
          class="ml-auto size-3.5 shrink-0 transition-transform group-data-[state=open]/paste:rotate-90"
        />
      </Collapsible.Trigger>
      <Collapsible.Content>
        <pre
          class="max-h-80 overflow-auto border-t bg-muted px-3 py-2 wrap-anywhere whitespace-pre-wrap">{paste.content}</pre>
      </Collapsible.Content>
    </Collapsible.Root>
  {/each}
</div>
