<script lang="ts">
  import { toneOf, type SessionStatus } from '#lib/sessions/status.js';

  let { status }: { status: SessionStatus | null } = $props();
</script>

<span class={['dot', status === null ? 'none' : toneOf(status)]} title={status ?? 'not started'}
></span>

<style>
  .dot {
    display: inline-block;
    flex-shrink: 0;
    width: 8px;
    height: 8px;
    border-radius: 50%;
  }

  .green {
    background: #3fb950;
  }

  .yellow {
    background: #e0b341;
  }

  .red {
    background: #ff7b72;
  }

  .grey {
    background: #777;
  }

  .none {
    border: 1px solid #555;
  }
</style>
