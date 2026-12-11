<script lang="ts">
  import ChevronUp from '@lucide/svelte/icons/chevron-up';
  import CircleX from '@lucide/svelte/icons/circle-x';
  import LoaderCircle from '@lucide/svelte/icons/loader-circle';
  import Wrench from '@lucide/svelte/icons/wrench';
  import * as Collapsible from '#lib/components/ui/collapsible/index.js';
  import { Button } from '#lib/components/ui/button/index.js';
  import type { Permission, ToolResult } from '#lib/sessions/conversation.js';
  import * as Code from '#lib/components/ai-elements/code/index.js';
  import { toolInputCode, toolOutputText, toolSummary } from '#lib/sessions/tools.js';

  let {
    open,
    onToggle,
    name,
    input,
    result,
    permission,
    onAllow,
    onDeny
  }: {
    open: boolean;
    onToggle: (open: boolean) => void;
    name: string;
    input: unknown;
    result: ToolResult | null;
    permission: Permission | null;
    onAllow: (requestId: string) => void;
    onDeny: (requestId: string) => void;
  } = $props();

  const asking = $derived(permission?.status === 'pending' ? permission : null);

  const summary = $derived(toolSummary(input));
  const detail = $derived(toolInputCode(input));
</script>

<Collapsible.Root {open} onOpenChange={onToggle} class="text-sm">
  <Collapsible.Trigger
    class={[
      'flex w-full min-w-0 items-center gap-2 text-left hover:text-foreground',
      result?.isError ? 'text-destructive' : 'text-muted-foreground'
    ]}
  >
    {#if result === null}
      <LoaderCircle class="size-3.5 shrink-0 animate-spin" />
    {:else if result.isError}
      <CircleX class="size-3.5 shrink-0" />
    {:else}
      <Wrench class="size-3.5 shrink-0" />
    {/if}
    <span class="shrink-0">{name}</span>
    <span class="truncate font-mono text-xs">{summary}</span>
  </Collapsible.Trigger>
  {#if asking}
    <div class="mt-1 flex items-center gap-2 pl-5.5">
      <span class="text-amber-400">Allow {name} to run?</span>
      <Button size="xs" onclick={() => onAllow(asking.requestId)}>Allow</Button>
      <Button size="xs" variant="outline" onclick={() => onDeny(asking.requestId)}>Deny</Button>
    </div>
  {/if}
  <Collapsible.Content class="mt-1.5 ml-1.5 flex flex-col gap-1.5 border-l pl-4">
    {#if open}
      <span class="font-mono text-xs text-muted-foreground">Input:</span>
      <Code.Root
        code={detail.code}
        lang={detail.lang}
        hideLines
        class="text-xs [&_pre]:pr-10 [&_pre]:break-all [&_pre]:whitespace-pre-wrap"
      >
        <Code.CopyButton />
      </Code.Root>
      {#if result}
        <span class="font-mono text-xs text-muted-foreground">Output:</span>
        <pre
          class={[
            'max-h-80 overflow-auto font-mono text-xs break-all whitespace-pre-wrap',
            result.isError ? 'text-destructive' : 'text-muted-foreground'
          ]}>{toolOutputText(result.output)}</pre>
      {/if}
      <Button
        variant="outline"
        size="xs"
        class="w-full"
        title="Fold"
        onclick={() => onToggle(false)}
      >
        <ChevronUp />
      </Button>
    {/if}
  </Collapsible.Content>
</Collapsible.Root>
