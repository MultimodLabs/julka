<script lang="ts">
  import * as PromptInput from '#lib/components/ai-elements/prompt-input/index.js';
  import { Textarea } from '#lib/components/ui/textarea/index.js';
  import type { Session } from '#lib/sessions/session.svelte.js';
  import ModelChooser from './ModelChooser.svelte';

  let { session }: { session: Session } = $props();

  const working = $derived(session.status === 'working');
  const blocked = $derived(working || session.sending || session.draft.trim() === '');

  function focus(field: HTMLTextAreaElement) {
    const typing = document.activeElement?.matches('input, textarea, [contenteditable]') ?? false;
    if (!typing) {
      field.focus();
    }
  }

  function sendOnEnter(event: KeyboardEvent & { currentTarget: HTMLTextAreaElement }) {
    if (event.key !== 'Enter' || event.shiftKey || event.isComposing) return;
    event.preventDefault();
    if (!blocked) {
      event.currentTarget.form?.requestSubmit();
    }
  }
</script>

<div class="p-3 pt-0">
  <PromptInput.Root clearOnSubmit={false} maxFiles={0} onSubmit={() => session.send()}>
    <PromptInput.Body>
      <Textarea
        bind:value={session.draft}
        placeholder="Ask Claude…"
        class="max-h-48 min-h-10 resize-none border-none bg-transparent p-3 text-sm shadow-none focus-visible:ring-0 md:text-sm dark:bg-transparent"
        onkeydown={sendOnEnter}
        {@attach focus}
      />
    </PromptInput.Body>
    <PromptInput.Toolbar>
      <PromptInput.Tools>
        {#if session.conversation.models.length > 0}
          <ModelChooser
            model={session.conversation.model}
            models={session.conversation.models}
            disabled={session.status !== 'idle'}
            onChoose={(model: string) => session.chooseModel(model)}
          />
        {/if}
      </PromptInput.Tools>
      <PromptInput.Submit
        size="icon-sm"
        status={working || session.sending ? 'submitted' : 'ready'}
        disabled={blocked}
      />
    </PromptInput.Toolbar>
  </PromptInput.Root>
</div>
