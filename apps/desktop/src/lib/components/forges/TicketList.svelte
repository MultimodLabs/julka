<script lang="ts">
  import * as Alert from '#lib/components/ui/alert/index.js';
  import * as Empty from '#lib/components/ui/empty/index.js';
  import * as Item from '#lib/components/ui/item/index.js';
  import { Button } from '#lib/components/ui/button/index.js';
  import { Spinner } from '#lib/components/ui/spinner/index.js';
  import { formatDistanceStrict } from 'date-fns';
  import type { Listing } from '#lib/forges/project-lists.svelte.js';
  import type { Ticket } from '#lib/bindings.js';

  let {
    listing,
    onOpen,
    onRefresh,
    onMakeTask,
    onStart
  }: {
    listing: Listing<Ticket>;
    onOpen: (url: string) => void;
    onRefresh: () => void;
    onMakeTask: (ticket: Ticket) => void;
    onStart: (ticket: Ticket) => void;
  } = $props();
</script>

<div class="flex min-h-0 flex-1 flex-col">
  <div class="flex items-center justify-between px-3 py-2">
    <span class="text-sm text-muted-foreground">
      {#if listing.items !== null}
        {listing.items.length} to start
      {/if}
    </span>
    <Button variant="ghost" size="sm" onclick={onRefresh} disabled={listing.loading}>
      {#if listing.loading}<Spinner />{/if}
      Refresh
    </Button>
  </div>
  {#if listing.failure}
    <Alert.Root variant="destructive" class="mx-3 w-auto">
      <Alert.Description>{listing.failure}</Alert.Description>
    </Alert.Root>
  {/if}
  {#if listing.items !== null && listing.items.length === 0}
    <Empty.Root>
      <Empty.Header>
        <Empty.Description>No ticket left to start.</Empty.Description>
      </Empty.Header>
    </Empty.Root>
  {:else if listing.items}
    <Item.Group class="min-h-0 flex-1 gap-0 overflow-y-auto px-1">
      {#each listing.items as ticket (ticket.number)}
        <Item.Root size="xs" role="listitem">
          <Item.Content class="min-w-0">
            <Item.Title class="w-full">
              <button class="truncate text-left hover:underline" onclick={() => onOpen(ticket.url)}>
                <span class="text-muted-foreground">#{ticket.number}</span>
                {ticket.title}
              </button>
            </Item.Title>
            <Item.Description>
              {ticket.author} · {formatDistanceStrict(ticket.openedAt, new Date(), {
                addSuffix: true
              })}
            </Item.Description>
          </Item.Content>
          <Item.Actions>
            <Button variant="outline" size="sm" onclick={() => onMakeTask(ticket)}>
              Make a task
            </Button>
            <Button variant="outline" size="sm" onclick={() => onStart(ticket)}>Start</Button>
          </Item.Actions>
        </Item.Root>
      {/each}
    </Item.Group>
  {/if}
</div>
