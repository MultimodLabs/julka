<script lang="ts">
  import { Textarea } from '#lib/components/ui/textarea/index.js';
  import { Button } from '#lib/components/ui/button/index.js';
  let { draft = $bindable(), onSend }: { draft: string; onSend: () => Promise<void> } = $props();

  let sending = $state(false);

  function focus(field: HTMLTextAreaElement) {
    const typing = document.activeElement?.matches('input, textarea, [contenteditable]') ?? false;
    if (!typing) {
      field.focus();
    }
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    sending = true;
    await onSend();
    sending = false;
  }
</script>

<form class="flex items-end gap-2 border-t p-3" onsubmit={submit}>
  <Textarea
    class="max-h-48 min-h-16 flex-1 resize-none overflow-y-auto text-sm md:text-sm"
    bind:value={draft}
    rows={3}
    placeholder="Ask Claude…"
    {@attach focus}
  />
  <Button type="submit" size="sm" disabled={sending || draft.trim() === ''}>Send</Button>
</form>
