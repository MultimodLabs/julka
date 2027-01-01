<script lang="ts">
  import * as Dialog from '#lib/components/ui/dialog/index.js';
  import * as Tabs from '#lib/components/ui/tabs/index.js';
  import ForgeList from '#lib/components/forges/ForgeList.svelte';
  import TicketList from '#lib/components/forges/TicketList.svelte';
  import { pullRequestsName } from '#lib/forges/label.js';
  import type { ProjectLists } from '#lib/forges/project-lists.svelte.js';
  import { unstarted } from '#lib/forges/ticket-work.js';
  import type { SessionGroup } from '#lib/workspace/sidebar.js';
  import type { ForgeAddress, Ticket } from '#lib/bindings.js';

  let {
    open = $bindable(),
    project,
    forge,
    lists,
    groups,
    onOpen,
    onMakeTask,
    onStart
  }: {
    open: boolean;
    project: string;
    forge: ForgeAddress;
    lists: ProjectLists;
    groups: SessionGroup[];
    onOpen: (url: string) => void;
    onMakeTask: (ticket: Ticket) => void;
    onStart: (ticket: Ticket) => void;
  } = $props();

  const pullRequests = $derived(pullRequestsName(forge.forge.kind));
</script>

<Dialog.Root bind:open>
  <Dialog.Content class="flex h-[80vh] flex-col sm:max-w-3xl">
    <Dialog.Header>
      <Dialog.Title>From an issue</Dialog.Title>
      <Dialog.Description>Make a task of a ticket, or start an agent on it.</Dialog.Description>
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
          listing={unstarted(lists.ticketsOf(project), groups)}
          {onOpen}
          onRefresh={() => void lists.show(project, 'tickets')}
          onMakeTask={(ticket: Ticket) => {
            open = false;
            onMakeTask(ticket);
          }}
          onStart={(ticket: Ticket) => {
            open = false;
            onStart(ticket);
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
