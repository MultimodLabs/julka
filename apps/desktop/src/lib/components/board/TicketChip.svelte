<script lang="ts">
  import { Badge } from '#lib/components/ui/badge/index.js';
  import type { TicketLink } from '#lib/bindings.js';

  let { ticket, onOpen }: { ticket: TicketLink; onOpen: (url: string) => void } = $props();
</script>

<button class="w-fit" title="Open issue #{ticket.number}" onclick={() => onOpen(ticket.url)}>
  <Badge variant="outline">#{ticket.number}</Badge>
</button>
