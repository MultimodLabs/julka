<script lang="ts">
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
    <button onclick={onAllow}>Allow</button>
    <button onclick={onDeny}>Deny</button>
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
