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

<div class="toolbar">
  <span class="title">
    <strong>{name}</strong>
    <span class="path">{displayPath}</span>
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
</div>

<style>
  .toolbar {
    display: flex;
    gap: 8px;
    align-items: center;
    padding: 8px 12px;
    border-bottom: 1px solid #333;
  }

  .title {
    display: flex;
    flex: 1;
    gap: 8px;
    align-items: baseline;
    min-width: 0;
  }

  .path {
    overflow: hidden;
    font-size: 12px;
    color: #888;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
