<script lang="ts">
  import * as Alert from '#lib/components/ui/alert/index.js';
  import * as Empty from '#lib/components/ui/empty/index.js';
  import { Spinner } from '#lib/components/ui/spinner/index.js';
  import { Button } from '#lib/components/ui/button/index.js';
  import SessionView from '#lib/components/session/SessionView.svelte';
  import type { Session } from '#lib/sessions/session.svelte.js';
  import { forgeLabel } from '#lib/forges/label.js';
  import type { ForgeAddress, Project } from '#lib/bindings.js';

  let {
    project,
    displayPath,
    forge,
    session,
    launching,
    onStart
  }: {
    project: Project;
    displayPath: string;
    forge: ForgeAddress | null;
    session: Session | null;
    launching: boolean;
    onStart: () => Promise<void>;
  } = $props();

  let starting = $state(false);
  let failure = $state<string | null>(null);

  async function start() {
    starting = true;
    failure = null;
    try {
      await onStart();
    } catch (error) {
      failure = error instanceof Error ? error.message : String(error);
    } finally {
      starting = false;
    }
  }
</script>

{#if session}
  <SessionView {session} />
{:else}
  <Empty.Root>
    <Empty.Header>
      <Empty.Title>{project.name}</Empty.Title>
      <Empty.Description>{displayPath}</Empty.Description>
      {#if forge}
        <Empty.Description>{forgeLabel(forge)}</Empty.Description>
      {/if}
    </Empty.Header>
    <Empty.Content>
      {#if launching || starting}
        <p class="flex items-center gap-2 text-sm text-muted-foreground">
          <Spinner /> Starting Claude…
        </p>
      {:else}
        <Button size="sm" onclick={start}>Start Claude</Button>
      {/if}
      {#if failure && !launching}
        <Alert.Root variant="destructive">
          <Alert.Description>{failure}</Alert.Description>
        </Alert.Root>
      {/if}
    </Empty.Content>
  </Empty.Root>
{/if}
