<script lang="ts">
  import Ellipsis from '@lucide/svelte/icons/ellipsis';
  import * as Card from '#lib/components/ui/card/index.js';
  import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.js';
  import { Button } from '#lib/components/ui/button/index.js';
  import type { Board } from '#lib/board/board.svelte.js';
  import TicketChip from './TicketChip.svelte';
  import { STAGES } from '#lib/board/stages.js';
  import { reveal } from '#lib/board/reveal.js';
  import type { Task } from '#lib/bindings.js';

  let {
    task,
    board,
    onOpen,
    onEdit
  }: {
    task: Task;
    board: Board;
    onOpen: (url: string) => void;
    onEdit: () => void;
  } = $props();

  const spotlit = $derived(board.spotlight === task.id);
</script>

<Card.Root
  size="sm"
  class={['gap-1 py-3', spotlit && 'ring-2 ring-primary']}
  {@attach reveal(spotlit)}
>
  <Card.Header class="px-3">
    <Card.Title class="text-sm">{task.title}</Card.Title>
    {#if task.objective}
      <Card.Description class="line-clamp-2 text-xs">{task.objective}</Card.Description>
    {/if}
    {#if task.ticket}
      <TicketChip ticket={task.ticket} {onOpen} />
    {/if}
    <Card.Action>
      <DropdownMenu.Root>
        <DropdownMenu.Trigger>
          {#snippet child({ props })}
            <Button {...props} variant="ghost" size="icon-xs" title="Actions for {task.title}">
              <Ellipsis />
            </Button>
          {/snippet}
        </DropdownMenu.Trigger>
        <DropdownMenu.Content align="end" class="text-xs">
          <DropdownMenu.Item onSelect={onEdit}>Edit…</DropdownMenu.Item>
          <DropdownMenu.Separator />
          {#each STAGES.filter((column) => column.stage !== task.stage) as column (column.stage)}
            <DropdownMenu.Item onSelect={() => board.sendTo(task.id, column.stage)}>
              Move to {column.label}
            </DropdownMenu.Item>
          {/each}
          <DropdownMenu.Item
            disabled={!board.canMoveUp(task.id)}
            onSelect={() => board.moveUp(task.id)}
          >
            Move up
          </DropdownMenu.Item>
          <DropdownMenu.Item
            disabled={!board.canMoveDown(task.id)}
            onSelect={() => board.moveDown(task.id)}
          >
            Move down
          </DropdownMenu.Item>
          <DropdownMenu.Separator />
          <DropdownMenu.Item onSelect={() => board.archive(task.id)}>Archive</DropdownMenu.Item>
        </DropdownMenu.Content>
      </DropdownMenu.Root>
    </Card.Action>
  </Card.Header>
</Card.Root>
