<script lang="ts">
  import * as Alert from '#lib/components/ui/alert/index.js';
  import * as Empty from '#lib/components/ui/empty/index.js';
  import * as Item from '#lib/components/ui/item/index.js';
  import { Badge } from '#lib/components/ui/badge/index.js';
  import { Button } from '#lib/components/ui/button/index.js';
  import { Spinner } from '#lib/components/ui/spinner/index.js';
  import { formatDistanceStrict } from 'date-fns';
  import type { Listing } from '#lib/forges/project-lists.svelte.js';
  import { statusLabels, type TicketStatus } from '#lib/forges/ticket-status.js';
  import type { PullRequest, Ticket } from '#lib/bindings.js';

  let {
    listing,
    nothing,
    onOpen,
    onRefresh,
    statusOf,
    onAct
  }: {
    listing: Listing<Ticket | PullRequest>;
    nothing: string;
    onOpen: (url: string) => void;
    onRefresh: () => void;
    statusOf?: (ticket: Ticket) => TicketStatus;
    onAct?: (ticket: Ticket, status: TicketStatus) => void;
  } = $props();
</script>

<div class="flex min-h-0 flex-1 flex-col">
  <div class="flex items-center justify-between px-3 py-2">
    <span class="text-sm text-muted-foreground">
      {listing.items === null ? '' : `${listing.items.length} open`}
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
  {#if listing.items?.length === 0}
    <Empty.Root>
      <Empty.Header>
        <Empty.Description>{nothing}</Empty.Description>
      </Empty.Header>
    </Empty.Root>
  {:else if listing.items}
    <Item.Group class="min-h-0 flex-1 gap-0 overflow-y-auto px-1">
      {#each listing.items as item (item.number)}
        <Item.Root size="xs" role="listitem">
          <Item.Content class="min-w-0">
            <Item.Title class="w-full">
              <button class="truncate text-left hover:underline" onclick={() => onOpen(item.url)}>
                <span class="text-muted-foreground">#{item.number}</span>
                {item.title}
              </button>
            </Item.Title>
            <Item.Description>
              {item.author} · {formatDistanceStrict(item.openedAt, new Date(), { addSuffix: true })}
            </Item.Description>
          </Item.Content>
          {#if statusOf && onAct}
            {@const status = statusOf(item)}
            {@const labels = statusLabels(status)}
            <Item.Actions>
              {#if labels.badge}
                <Badge variant="secondary">{labels.badge}</Badge>
              {/if}
              <Button variant="outline" size="sm" onclick={() => onAct(item, status)}>
                {labels.action}
              </Button>
            </Item.Actions>
          {/if}
        </Item.Root>
      {/each}
    </Item.Group>
  {/if}
</div>
