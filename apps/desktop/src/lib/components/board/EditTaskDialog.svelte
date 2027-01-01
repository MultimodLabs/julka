<script lang="ts">
  import { untrack } from 'svelte';
  import * as Dialog from '#lib/components/ui/dialog/index.js';
  import { Button } from '#lib/components/ui/button/index.js';
  import { Input } from '#lib/components/ui/input/index.js';
  import { Textarea } from '#lib/components/ui/textarea/index.js';
  import type { Task } from '#lib/bindings.js';

  let {
    task,
    onSave,
    onClose
  }: {
    task: Task;
    onSave: (title: string, objective: string) => Promise<boolean>;
    onClose: () => void;
  } = $props();

  let title = $state(untrack(() => task.title));
  let objective = $state(untrack(() => task.objective));

  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (await onSave(title, objective)) {
      onClose();
    }
  }
</script>

<Dialog.Root open onOpenChange={(open) => !open && onClose()}>
  <Dialog.Content>
    <form class="flex flex-col gap-4" onsubmit={save}>
      <Dialog.Header>
        <Dialog.Title>Edit task</Dialog.Title>
      </Dialog.Header>
      <Input bind:value={title} aria-label="Title" />
      <Textarea bind:value={objective} placeholder="Objective (optional)" aria-label="Objective" />
      <Dialog.Footer>
        <Button type="button" variant="outline" onclick={onClose}>Cancel</Button>
        <Button type="submit" disabled={title.trim() === ''}>Save</Button>
      </Dialog.Footer>
    </form>
  </Dialog.Content>
</Dialog.Root>
