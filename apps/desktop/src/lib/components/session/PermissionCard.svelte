<script lang="ts">
  import * as Card from '#lib/components/ui/card/index.js';
  import { Button } from '#lib/components/ui/button/index.js';
  import type { PermissionStatus } from '#lib/sessions/conversation.js';

  let {
    toolName,
    input,
    status,
    onAllow,
    onDeny
  }: {
    toolName: string | null;
    input: unknown;
    status: PermissionStatus;
    onAllow: () => void;
    onDeny: () => void;
  } = $props();
</script>

<Card.Root size="sm" class="my-2 ring-amber-400/40">
  <Card.Header>
    <Card.Title>{toolName ?? 'A tool'} wants to run</Card.Title>
  </Card.Header>
  <Card.Content>
    <pre
      class="overflow-x-auto rounded-md bg-muted p-2 text-xs whitespace-pre-wrap">{JSON.stringify(
        input,
        null,
        2
      )}</pre>
  </Card.Content>
  <Card.Footer class="gap-2">
    {#if status === 'pending'}
      <Button size="sm" onclick={onAllow}>Allow</Button>
      <Button variant="outline" size="sm" onclick={onDeny}>Deny</Button>
    {:else}
      <span class="text-xs text-muted-foreground">{status}</span>
    {/if}
  </Card.Footer>
</Card.Root>
