<script lang="ts">
  import * as Alert from '#lib/components/ui/alert/index.js';
  import * as Empty from '#lib/components/ui/empty/index.js';
  import { Button } from '#lib/components/ui/button/index.js';
  import { Spinner } from '#lib/components/ui/spinner/index.js';
  import { ago } from '#lib/forges/ago.js';
  import type { Listing } from '#lib/forges/project-lists.svelte.js';
  import type { PullRequest, Ticket } from '#lib/bindings.js';

  let {
    listing,
    nothing,
    onOpen,
    onRefresh
  }: {
    listing: Listing<Ticket | PullRequest>;
    nothing: string;
    onOpen: (url: string) => void;
    onRefresh: () => void;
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
    <ul class="min-h-0 flex-1 overflow-y-auto px-1">
      {#each listing.items as item (item.number)}
        <li>
          <Button
            variant="ghost"
            class="h-auto w-full flex-col items-start gap-0.5 px-2 py-1.5 text-left"
            onclick={() => onOpen(item.url)}
          >
            <span class="w-full truncate">
              <span class="text-muted-foreground">#{item.number}</span>
              {item.title}
            </span>
            <span class="text-xs text-muted-foreground">
              {item.author} · {ago(item.openedAt, new Date())}
            </span>
          </Button>
        </li>
      {/each}
    </ul>
  {/if}
</div>
