<script lang="ts">
  import type { Snippet } from 'svelte';
  import * as Tabs from '#lib/components/ui/tabs/index.js';
  import ForgeList from '#lib/components/forges/ForgeList.svelte';
  import TicketList from '#lib/components/forges/TicketList.svelte';
  import type { SessionStatus } from '#lib/sessions/status.js';
  import { pullRequestsName } from '#lib/forges/label.js';
  import type { ProjectLists, Tab } from '#lib/forges/project-lists.svelte.js';
  import type { ForgeAddress, Ticket } from '#lib/bindings.js';
  import type { TicketStatus } from '#lib/forges/ticket-status.js';

  let {
    project,
    forge,
    lists,
    onOpen,
    onActOnTicket,
    liveOf,
    home
  }: {
    project: string;
    forge: ForgeAddress | null;
    lists: ProjectLists;
    onOpen: (url: string) => void;
    onActOnTicket: (ticket: Ticket, status: TicketStatus) => void;
    liveOf: (status: TicketStatus) => SessionStatus | null;
    home: Snippet;
  } = $props();

  const pullRequests = $derived(pullRequestsName(forge?.forge.kind ?? 'github'));

  function show(tab: Tab) {
    void lists.show(project, tab);
  }
</script>

<Tabs.Root
  value={forge ? lists.tabOf(project) : 'home'}
  onValueChange={(tab) => show(tab as Tab)}
  class="flex min-h-0 flex-1 flex-col"
>
  {#if forge}
    <Tabs.List class="mx-3 mt-2">
      <Tabs.Trigger value="home">Home</Tabs.Trigger>
      <Tabs.Trigger value="tickets">Tickets</Tabs.Trigger>
      <Tabs.Trigger value="pullRequests">{pullRequests.plural}</Tabs.Trigger>
    </Tabs.List>
  {/if}
  <Tabs.Content value="home" class="flex min-h-0 flex-1 flex-col">
    {@render home()}
  </Tabs.Content>
  <Tabs.Content value="tickets" class="flex min-h-0 flex-1 flex-col">
    <TicketList
      listing={lists.ticketsOf(project)}
      {onOpen}
      onRefresh={() => show('tickets')}
      statusOf={(ticket: Ticket) => lists.statusOf(project, ticket)}
      {liveOf}
      onAct={onActOnTicket}
    />
  </Tabs.Content>
  <Tabs.Content value="pullRequests" class="flex min-h-0 flex-1 flex-col">
    <ForgeList
      listing={lists.pullRequestsOf(project)}
      nothing={pullRequests.none}
      {onOpen}
      onRefresh={() => show('pullRequests')}
    />
  </Tabs.Content>
</Tabs.Root>
