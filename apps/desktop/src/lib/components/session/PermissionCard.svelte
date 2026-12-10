<script lang="ts">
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

<div class="permission">
  <span>{toolName ?? 'A tool'} wants to run</span>
  <pre>{JSON.stringify(input, null, 2)}</pre>
  {#if status === 'pending'}
    <Button size="sm" onclick={onAllow}>Allow</Button>
    <Button variant="outline" size="sm" onclick={onDeny}>Deny</Button>
  {:else}
    <span class="status">{status}</span>
  {/if}
</div>

<style>
  .permission {
    padding: 8px;
    margin: 8px 0;
    border: 1px solid #e0b341;
    border-radius: 4px;
  }

  .status {
    color: #999;
  }
</style>
