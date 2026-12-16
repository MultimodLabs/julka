<script lang="ts">
  import * as Empty from '#lib/components/ui/empty/index.js';
  import * as Item from '#lib/components/ui/item/index.js';
  import { Button } from '#lib/components/ui/button/index.js';
  import Plus from '@lucide/svelte/icons/plus';
  import SessionIcon from '#lib/components/SessionIcon.svelte';
  import { progressLabel, readableTitle, ticketGroups } from '#lib/forges/ticket-work.js';
  import { liveStatus } from '#lib/workspace/activity.js';
  import type { SessionGroup } from '#lib/workspace/sidebar.js';
  import type { Project } from '#lib/bindings.js';

  let {
    project,
    groups,
    onStartClaude,
    onNewTask,
    onOpenWorktree
  }: {
    project: Project;
    groups: SessionGroup[];
    onStartClaude: () => void;
    onNewTask: () => void;
    onOpenWorktree: (folder: string) => void;
  } = $props();

  const started = $derived(ticketGroups(groups));
</script>

<div class="flex min-h-0 flex-1 flex-col">
  <div class="flex items-center justify-between gap-2 px-3 pt-3">
    <h2 class="text-sm font-medium">{project.name}</h2>
    <div class="flex gap-2">
      <Button variant="outline" size="sm" onclick={onStartClaude}>Start Claude</Button>
      <Button size="sm" onclick={onNewTask}><Plus />New task</Button>
    </div>
  </div>
  <span class="px-3 py-2 text-sm text-muted-foreground">{started.length} in progress</span>
  {#if started.length === 0}
    <Empty.Root>
      <Empty.Header>
        <Empty.Description>No task in progress.</Empty.Description>
      </Empty.Header>
    </Empty.Root>
  {:else}
    <Item.Group class="min-h-0 flex-1 gap-0 overflow-y-auto px-1">
      {#each started as group (group.folder)}
        {@const live = liveStatus(group)}
        <Item.Root size="xs" role="listitem">
          <Item.Content class="min-w-0">
            <Item.Title class="w-full">
              <span class="truncate">
                <span class="text-muted-foreground">#{group.ticket.number}</span>
                {readableTitle(group.ticket.title ?? group.name)}
              </span>
            </Item.Title>
            <Item.Description>{group.head}</Item.Description>
          </Item.Content>
          <Item.Actions>
            <span class="flex items-center gap-1.5 text-xs text-muted-foreground">
              {#if live}
                <SessionIcon status={live} />
              {/if}
              {progressLabel(live)}
            </span>
            <Button variant="outline" size="sm" onclick={() => onOpenWorktree(group.folder)}>
              Open
            </Button>
          </Item.Actions>
        </Item.Root>
      {/each}
    </Item.Group>
  {/if}
</div>
