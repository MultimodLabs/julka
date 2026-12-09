<script lang="ts">
  import * as Select from '#lib/components/ui/select/index.js';
  import type { ModelChoice } from '#lib/bindings.js';

  let {
    model,
    models,
    disabled,
    onChoose
  }: {
    model: string | null;
    models: readonly ModelChoice[];
    disabled: boolean;
    onChoose: (model: string) => void;
  } = $props();

  const label = $derived(models.find((choice) => choice.id === model)?.name ?? model ?? 'Model');
</script>

<Select.Root
  type="single"
  bind:value={() => model ?? '', (chosen: string) => onChoose(chosen)}
  {disabled}
>
  <Select.Trigger size="sm" class="h-7 min-w-28 gap-1 text-xs" title="Model">
    {label}
  </Select.Trigger>
  <Select.Content>
    {#each models as choice (choice.id)}
      <Select.Item value={choice.id} label={choice.name} class="text-xs" />
    {/each}
  </Select.Content>
</Select.Root>
