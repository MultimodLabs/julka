<script lang="ts">
  import Check from '@lucide/svelte/icons/check';
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import * as ModelSelector from '#lib/components/ai-elements/model-selector/index.js';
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

  let open = $state(false);

  $effect(() => {
    if (disabled) open = false;
  });
  const label = $derived(models.find((choice) => choice.id === model)?.name ?? model ?? 'Model');
</script>

<ModelSelector.Root bind:open>
  <ModelSelector.Trigger
    class="flex h-7 items-center gap-1 rounded-md px-2 text-xs text-muted-foreground hover:bg-muted hover:text-foreground disabled:pointer-events-none disabled:opacity-50"
    title="Model"
    {disabled}
  >
    {label}
    <ChevronDown class="size-3" />
  </ModelSelector.Trigger>
  <ModelSelector.Content>
    <ModelSelector.Input placeholder="Search models…" />
    <ModelSelector.List>
      <ModelSelector.Empty>No model found.</ModelSelector.Empty>
      <ModelSelector.Group>
        {#each models as choice (choice.id)}
          <ModelSelector.Item
            value={choice.id}
            keywords={[choice.name]}
            onSelect={() => {
              if (!disabled) onChoose(choice.id);
              open = false;
            }}
          >
            <ModelSelector.Name>{choice.name}</ModelSelector.Name>
            {#if choice.id === model}
              <Check class="ml-auto size-4" />
            {/if}
          </ModelSelector.Item>
        {/each}
      </ModelSelector.Group>
    </ModelSelector.List>
  </ModelSelector.Content>
</ModelSelector.Root>
