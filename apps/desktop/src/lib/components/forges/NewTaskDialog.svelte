<script lang="ts">
  import * as Dialog from '#lib/components/ui/dialog/index.js';
  import * as Tabs from '#lib/components/ui/tabs/index.js';
  import ForgeList from '#lib/components/forges/ForgeList.svelte';
  import TicketList from '#lib/components/forges/TicketList.svelte';
  import { pullRequestsName } from '#lib/forges/label.js';
  import type { ProjectLists } from '#lib/forges/project-lists.svelte.js';
  import type { TicketStatus } from '#lib/forges/ticket-status.js';
  import type { SessionStatus } from '#lib/sessions/status.js';
  import type { ForgeAddress, Ticket } from '#lib/bindings.js';

  let {
    open = $bindable(),
    project,
    forge,
    lists,
    onOpen,
    liveOf,
    onAct
  }: {
    open: boolean;
    project: string;
    forge: ForgeAddress;
    lists: ProjectLists;
    onOpen: (url: string) => void;
    liveOf: (status: TicketStatus) => SessionStatus | null;
    onAct: (ticket: Ticket, status: TicketStatus) => void;
  } = $props();

  const pullRequests = $derived(pullRequestsName(forge.forge.kind));
</script>

<Dialog.Root bind:open>
  <Dialog.Content class="flex h-[80vh] flex-col sm:max-w-3xl">
    <Dialog.Header>
      <Dialog.Title>New task</Dialog.Title>
      <Dialog.Description>Pick a ticket to start an agent on it.</Dialog.Description>
    </Dialog.Header>
    <Tabs.Root
      value="tickets"
      onValueChange={(tab) => {
        if (tab === 'pullRequests') void lists.show(project, 'pullRequests');
      }}
      class="flex min-h-0 flex-1 flex-col"
    >
      <Tabs.List>
        <Tabs.Trigger value="tickets">Tickets</Tabs.Trigger>
        <Tabs.Trigger value="pullRequests">{pullRequests.plural}</Tabs.Trigger>
      </Tabs.List>
      <Tabs.Content value="tickets" class="flex min-h-0 flex-1 flex-col">
        <TicketList
          listing={lists.ticketsOf(project)}
          section="toStart"
          {onOpen}
          onRefresh={() => void lists.show(project, 'tickets')}
          statusOf={(ticket: Ticket) => lists.statusOf(project, ticket)}
          {liveOf}
          onAct={(ticket: Ticket, status: TicketStatus) => {
            open = false;
            onAct(ticket, status);
          }}
        />
      </Tabs.Content>
      <Tabs.Content value="pullRequests" class="flex min-h-0 flex-1 flex-col">
        <ForgeList
          listing={lists.pullRequestsOf(project)}
          nothing={pullRequests.none}
          {onOpen}
          onRefresh={() => void lists.show(project, 'pullRequests')}
        />
      </Tabs.Content>
    </Tabs.Root>
  </Dialog.Content>
</Dialog.Root>
