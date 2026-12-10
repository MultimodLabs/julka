<script lang="ts">
  import { Button } from '#lib/components/ui/button/index.js';
  import StatusBadge from '#lib/components/StatusBadge.svelte';
  import type { ModelChoice } from '#lib/bindings.js';
  import ModelPicker from './ModelPicker.svelte';
  import type { SessionStatus } from '#lib/sessions/status.js';

  let {
    name,
    displayPath,
    status,
    running,
    starting,
    model,
    models,
    onChooseModel,
    onStop,
    onRestart
  }: {
    name: string;
    displayPath: string;
    status: SessionStatus;
    running: boolean;
    starting: boolean;
    model: string | null;
    models: readonly ModelChoice[];
    onChooseModel: (model: string) => void;
    onStop: () => void;
    onRestart: () => void;
  } = $props();
</script>

<header class="flex h-12 shrink-0 items-center gap-2 border-b px-3">
  <span class="flex min-w-0 flex-1 items-baseline gap-2">
    <strong class="text-sm font-semibold">{name}</strong>
    <span class="truncate text-xs text-muted-foreground">{displayPath}</span>
  </span>
  {#if models.length > 0}
    <ModelPicker {model} {models} disabled={status !== 'idle'} onChoose={onChooseModel} />
  {/if}
  <StatusBadge {status} />
  {#if running}
    <Button variant="outline" size="sm" onclick={onStop}>Stop</Button>
  {:else}
    <Button variant="outline" size="sm" onclick={onRestart} disabled={starting}>
      Start Claude again
    </Button>
  {/if}
</header>
