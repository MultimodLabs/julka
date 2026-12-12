<script lang="ts">
  import { Button } from '#lib/components/ui/button/index.js';
  import Plus from '@lucide/svelte/icons/plus';
  import NewTaskDialog from '#lib/components/forges/NewTaskDialog.svelte';
  import TicketList from '#lib/components/forges/TicketList.svelte';
  import type { ProjectLists } from '#lib/forges/project-lists.svelte.js';
  import type { TicketStatus } from '#lib/forges/ticket-status.js';
  import type { SessionStatus } from '#lib/sessions/status.js';
  import type { ForgeAddress, Project, Ticket } from '#lib/bindings.js';

  let {
    project,
    forge,
    lists,
    onOpen,
    onStartClaude,
    liveOf,
    onActOnTicket
  }: {
    project: Project;
    forge: ForgeAddress;
    lists: ProjectLists;
    onOpen: (url: string) => void;
    onStartClaude: () => void;
    liveOf: (status: TicketStatus) => SessionStatus | null;
    onActOnTicket: (ticket: Ticket, status: TicketStatus) => void;
  } = $props();

  let choosing = $state(false);
</script>

<div class="flex min-h-0 flex-1 flex-col">
  <div class="flex items-center justify-between gap-2 px-3 pt-3">
    <h2 class="text-sm font-medium">{project.name}</h2>
    <div class="flex gap-2">
      <Button variant="outline" size="sm" onclick={onStartClaude}>Start Claude</Button>
      <Button size="sm" onclick={() => (choosing = true)}><Plus />New task</Button>
    </div>
  </div>
  <TicketList
    listing={lists.ticketsOf(project.path)}
    section="started"
    {onOpen}
    onRefresh={() => void lists.show(project.path, 'tickets')}
    statusOf={(ticket: Ticket) => lists.statusOf(project.path, ticket)}
    {liveOf}
    onAct={onActOnTicket}
  />
</div>

<NewTaskDialog
  bind:open={choosing}
  project={project.path}
  {forge}
  {lists}
  {onOpen}
  {liveOf}
  onAct={onActOnTicket}
/>
