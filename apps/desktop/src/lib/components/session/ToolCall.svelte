<script lang="ts">
  import ChevronRight from '@lucide/svelte/icons/chevron-right';
  import CircleCheck from '@lucide/svelte/icons/circle-check';
  import CircleX from '@lucide/svelte/icons/circle-x';
  import LoaderCircle from '@lucide/svelte/icons/loader-circle';
  import * as Collapsible from '#lib/components/ui/collapsible/index.js';
  import { Button } from '#lib/components/ui/button/index.js';
  import type { Permission, ToolResult } from '#lib/sessions/conversation.js';
  import { toolSummary } from '#lib/sessions/tools.js';

  let {
    name,
    input,
    result,
    permission,
    onAllow,
    onDeny
  }: {
    name: string;
    input: unknown;
    result: ToolResult | null;
    permission: Permission | null;
    onAllow: (requestId: string) => void;
    onDeny: (requestId: string) => void;
  } = $props();

  const asking = $derived(permission?.status === 'pending' ? permission : null);
  let open = $derived(asking !== null);

  const summary = $derived(toolSummary(input));
</script>

<Collapsible.Root
  bind:open
  class={['group rounded text-xs', asking && 'border border-amber-400/60 bg-amber-400/5 py-1 pr-1']}
>
  <Collapsible.Trigger
    class="flex w-full items-center gap-2 rounded border-0 bg-transparent px-1 py-0.5 text-left hover:bg-muted/50"
  >
    {#if result?.isError}
      <CircleX class="size-3.5 shrink-0 text-red-400" />
    {:else if result}
      <CircleCheck class="size-3.5 shrink-0 text-green-500" />
    {:else}
      <LoaderCircle class="size-3.5 shrink-0 animate-spin text-amber-400" />
    {/if}
    <span class="shrink-0 font-medium">{name}</span>
    <span class="truncate font-mono text-muted-foreground">{summary}</span>
    <ChevronRight
      class="ml-auto size-3.5 shrink-0 text-muted-foreground transition-transform group-data-[state=open]:rotate-90"
    />
  </Collapsible.Trigger>
  {#if asking}
    <div class="mt-1 flex items-center gap-2 pl-6">
      <span class="text-amber-400">Allow {name} to run?</span>
      <Button size="xs" onclick={() => onAllow(asking.requestId)}>Allow</Button>
      <Button size="xs" variant="outline" onclick={() => onDeny(asking.requestId)}>Deny</Button>
    </div>
  {/if}
  <Collapsible.Content class="mt-1 space-y-1 pl-5">
    <pre
      class="overflow-x-auto rounded-md bg-muted p-2 text-xs whitespace-pre-wrap">{JSON.stringify(
        input,
        null,
        2
      )}</pre>
    {#if result}
      <pre
        class={[
          'overflow-x-auto rounded-md bg-muted p-2 text-xs whitespace-pre-wrap',
          result.isError ? 'text-destructive' : 'text-muted-foreground'
        ]}>{result.output}</pre>
    {/if}
  </Collapsible.Content>
</Collapsible.Root>
