<script lang="ts">
  import { Button } from '#lib/components/ui/button/index.js';
  import StatusBadge from '#lib/components/StatusBadge.svelte';
  import type { ModelChoice } from '#lib/bindings.js';
  import ModelPicker from './ModelPicker.svelte';
  import type { SessionStatus } from '#lib/sessions/status.js';

  let {
    status,
    running,
    starting,
    model,
    models,
    onChooseModel,
    onStop,
    onRestart
  }: {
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
