<script lang="ts">
  import Plus from '@lucide/svelte/icons/plus';
  import { Button } from '#lib/components/ui/button/index.js';
  import { Input } from '#lib/components/ui/input/index.js';
  import { Textarea } from '#lib/components/ui/textarea/index.js';

  let {
    onCreate
  }: {
    onCreate: (title: string, objective: string) => Promise<boolean>;
  } = $props();

  let title = $state('');
  let objective = $state('');
  let describing = $state(false);

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (await onCreate(title, objective)) {
      title = '';
      objective = '';
      describing = false;
    }
  }
</script>

<form class="flex flex-col gap-2" onsubmit={submit}>
  <div class="flex gap-2">
    <Input bind:value={title} placeholder="New task" aria-label="New task title" />
    <Button
      type="button"
      variant="ghost"
      size="sm"
      onclick={() => (describing = !describing)}
      aria-expanded={describing}
    >
      Objective
    </Button>
    <Button type="submit" size="sm" disabled={title.trim() === ''}><Plus />Add</Button>
  </div>
  {#if describing}
    <Textarea
      bind:value={objective}
      placeholder="What should be true once it is done (optional)"
      aria-label="New task objective"
    />
  {/if}
</form>
