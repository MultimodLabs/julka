<script lang="ts">
  import type { Snippet } from 'svelte';
  import * as Tabs from '#lib/components/ui/tabs/index.js';
  import ForgeList from '#lib/components/forges/ForgeList.svelte';
  import type { ProjectLists, Tab } from '#lib/forges/project-lists.svelte.js';
  import type { ForgeAddress } from '#lib/bindings.js';

  let {
    project,
    forge,
    lists,
    onOpen,
    home
  }: {
    project: string;
    forge: ForgeAddress | null;
    lists: ProjectLists;
    onOpen: (url: string) => void;
    home: Snippet;
  } = $props();

  const pullRequests = $derived(
    forge?.forge.kind === 'gitlab' ? 'Merge requests' : 'Pull requests'
  );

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
      <Tabs.Trigger value="pullRequests">{pullRequests}</Tabs.Trigger>
    </Tabs.List>
  {/if}
  <Tabs.Content value="home" class="flex min-h-0 flex-1 flex-col">
    {@render home()}
  </Tabs.Content>
  <Tabs.Content value="tickets" class="flex min-h-0 flex-1 flex-col">
    <ForgeList
      listing={lists.ticketsOf(project)}
      nothing="No open ticket."
      {onOpen}
      onRefresh={() => show('tickets')}
    />
  </Tabs.Content>
  <Tabs.Content value="pullRequests" class="flex min-h-0 flex-1 flex-col">
    <ForgeList
      listing={lists.pullRequestsOf(project)}
      nothing={`No open ${pullRequests.toLowerCase().slice(0, -1)}.`}
      {onOpen}
      onRefresh={() => show('pullRequests')}
    />
  </Tabs.Content>
</Tabs.Root>
