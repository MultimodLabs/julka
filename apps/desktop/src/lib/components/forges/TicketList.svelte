<script lang="ts">
  import * as Alert from '#lib/components/ui/alert/index.js';
  import * as Empty from '#lib/components/ui/empty/index.js';
  import * as Item from '#lib/components/ui/item/index.js';
  import { Badge } from '#lib/components/ui/badge/index.js';
  import { Button } from '#lib/components/ui/button/index.js';
  import { Spinner } from '#lib/components/ui/spinner/index.js';
  import SessionIcon from '#lib/components/SessionIcon.svelte';
  import { formatDistanceStrict } from 'date-fns';
  import type { Listing } from '#lib/forges/project-lists.svelte.js';
  import { statusLabels, type TicketStatus } from '#lib/forges/ticket-status.js';
  import { progressLabel, ticketSections } from '#lib/forges/ticket-sections.js';
  import type { SessionStatus } from '#lib/sessions/status.js';
  import type { Ticket } from '#lib/bindings.js';

  let {
    listing,
    onOpen,
    onRefresh,
    section,
    statusOf,
    liveOf,
    onAct
  }: {
    listing: Listing<Ticket>;
    onOpen: (url: string) => void;
    onRefresh: () => void;
    section: 'started' | 'toStart';
    statusOf: (ticket: Ticket) => TicketStatus;
    liveOf: (status: TicketStatus) => SessionStatus | null;
    onAct: (ticket: Ticket, status: TicketStatus) => void;
  } = $props();

  const sections = $derived(ticketSections(listing.items ?? [], statusOf));
  const count = $derived(section === 'started' ? sections.started.length : sections.toStart.length);
</script>

{#snippet row(ticket: Ticket, status: TicketStatus)}
  {@const labels = statusLabels(status)}
  <Item.Root size="xs" role="listitem">
    <Item.Content class="min-w-0">
      <Item.Title class="w-full">
        <button class="truncate text-left hover:underline" onclick={() => onOpen(ticket.url)}>
          <span class="text-muted-foreground">#{ticket.number}</span>
          {ticket.title}
        </button>
      </Item.Title>
      <Item.Description>
        {ticket.author} · {formatDistanceStrict(ticket.openedAt, new Date(), { addSuffix: true })}
      </Item.Description>
    </Item.Content>
    <Item.Actions>
      {#if status.kind !== 'new'}
        {@const live = liveOf(status)}
        <span class="flex items-center gap-1.5 text-xs text-muted-foreground">
          {#if live}
            <SessionIcon status={live} />
          {/if}
          {progressLabel(live)}
        </span>
      {/if}
      {#if labels.badge}
        <Badge variant="secondary">{labels.badge}</Badge>
      {/if}
      <Button variant="outline" size="sm" onclick={() => onAct(ticket, status)}>
        {labels.action}
      </Button>
    </Item.Actions>
  </Item.Root>
{/snippet}

<div class="flex min-h-0 flex-1 flex-col">
  <div class="flex items-center justify-between px-3 py-2">
    <span class="text-sm text-muted-foreground">
      {#if listing.items !== null}
        {section === 'started' ? `${count} in progress` : `${count} to start`}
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
  {#if listing.items !== null && count === 0}
    <Empty.Root>
      <Empty.Header>
        <Empty.Description>
          {section === 'started' ? 'No task in progress.' : 'No ticket left to start.'}
        </Empty.Description>
      </Empty.Header>
    </Empty.Root>
  {:else if listing.items}
    <Item.Group class="min-h-0 flex-1 gap-0 overflow-y-auto px-1">
      {#if section === 'started'}
        {#each sections.started as started (started.ticket.number)}
          {@render row(started.ticket, started.status)}
        {/each}
      {:else}
        {#each sections.toStart as ticket (ticket.number)}
          {@render row(ticket, { kind: 'new' })}
        {/each}
      {/if}
    </Item.Group>
  {/if}
</div>
