<script lang="ts">
  import type { Snippet } from 'svelte';
  import * as Alert from '#lib/components/ui/alert/index.js';
  import * as Card from '#lib/components/ui/card/index.js';
  import * as Empty from '#lib/components/ui/empty/index.js';
  import { Button } from '#lib/components/ui/button/index.js';
  import NewTaskForm from './NewTaskForm.svelte';
  import TaskCard from './TaskCard.svelte';
  import EditTaskDialog from './EditTaskDialog.svelte';
  import TicketChip from './TicketChip.svelte';
  import type { Board } from '#lib/board/board.svelte.js';
  import { STAGES } from '#lib/board/stages.js';
  import { reveal } from '#lib/board/reveal.js';
  import type { Project, Task } from '#lib/bindings.js';

  let {
    project,
    board,
    onOpen,
    actions
  }: { project: Project; board: Board; onOpen: (url: string) => void; actions?: Snippet } =
    $props();

  let editing = $state<Task | null>(null);

  $effect(() => {
    void board.load();
  });
</script>

<div class="flex min-h-0 flex-1 flex-col gap-3 p-3">
  <div class="flex items-center justify-between gap-2">
    <h2 class="text-sm font-medium">{project.name}</h2>
    <div class="flex gap-2">
      <Button
        variant={board.showingArchive ? 'secondary' : 'ghost'}
        size="sm"
        onclick={() => (board.showingArchive = !board.showingArchive)}
      >
        Archive ({board.archived.length})
      </Button>
      {@render actions?.()}
    </div>
  </div>
  {#if board.failure}
    <Alert.Root variant="destructive">
      <Alert.Description>{board.failure}</Alert.Description>
    </Alert.Root>
  {/if}
  {#if board.showingArchive}
    {#if board.archived.length === 0}
      <Empty.Root>
        <Empty.Header>
          <Empty.Description>No archived task.</Empty.Description>
        </Empty.Header>
      </Empty.Root>
    {:else}
      <div class="flex min-h-0 flex-col gap-2 overflow-y-auto p-px">
        {#each board.archived as task (task.id)}
          <Card.Root
            size="sm"
            class={['py-3', board.spotlight === task.id && 'ring-2 ring-primary']}
            {@attach reveal(board.spotlight === task.id)}
          >
            <Card.Header class="px-3">
              <Card.Title class="text-sm">{task.title}</Card.Title>
              <Card.Description class="flex items-center gap-2 text-xs">
                {STAGES.find(({ stage }) => stage === task.stage)?.label}
                {#if task.ticket}
                  <TicketChip ticket={task.ticket} {onOpen} />
                {/if}
              </Card.Description>
              <Card.Action>
                <Button variant="outline" size="sm" onclick={() => board.unarchive(task.id)}>
                  Unarchive
                </Button>
              </Card.Action>
            </Card.Header>
          </Card.Root>
        {/each}
      </div>
    {/if}
  {:else}
    <NewTaskForm onCreate={(title: string, objective: string) => board.create(title, objective)} />
    {#if board.empty}
      <Empty.Root>
        <Empty.Header>
          <Empty.Title>No task yet</Empty.Title>
          <Empty.Description>Write the first thing to do above, then press Add.</Empty.Description>
        </Empty.Header>
      </Empty.Root>
    {:else}
      <div class="grid min-h-0 flex-1 grid-cols-4 gap-3">
        {#each STAGES as { stage, label } (stage)}
          <section class="flex min-h-0 flex-col gap-2 rounded-lg bg-muted/50 p-2">
            <h3 class="px-1 text-xs font-medium text-muted-foreground">
              {label}
              <span class="ml-1">{board.columns[stage].length}</span>
            </h3>
            <div class="flex min-h-0 flex-col gap-2 overflow-y-auto p-px">
              {#each board.columns[stage] as task (task.id)}
                <TaskCard {task} {board} {onOpen} onEdit={() => (editing = task)} />
              {/each}
            </div>
          </section>
        {/each}
      </div>
    {/if}
  {/if}
</div>

{#if editing}
  {@const task = editing}
  <EditTaskDialog
    {task}
    onSave={(title: string, objective: string) => board.edit(task.id, title, objective)}
    onClose={() => (editing = null)}
  />
{/if}
