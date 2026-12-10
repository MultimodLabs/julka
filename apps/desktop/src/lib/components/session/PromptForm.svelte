<script lang="ts">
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

<form onsubmit={submit}>
  <textarea bind:value={draft} rows="3" placeholder="Ask Claude…" {@attach focus}></textarea>
  <button type="submit" disabled={sending || draft.trim() === ''}>Send</button>
</form>

<style>
  form {
    display: flex;
    gap: 8px;
    align-items: center;
    padding: 8px 12px;
    border-top: 1px solid #333;
  }

  textarea {
    flex: 1;
    color: inherit;
    font: inherit;
    background: #242424;
    border: 1px solid #333;
    border-radius: 4px;
  }
</style>
