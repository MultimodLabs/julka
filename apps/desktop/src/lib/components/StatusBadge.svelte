<script lang="ts">
  import { toneOf, type SessionStatus } from '#lib/sessions/status.js';

  let { status }: { status: SessionStatus } = $props();
</script>

<span class="badge {toneOf(status)}">{status}</span>

<style>
  .badge {
    padding: 1px 8px;
    font-size: 12px;
    border-radius: 999px;
  }

  .green {
    color: #3fb950;
    border: 1px solid #3fb950;
  }

  .yellow {
    color: #e0b341;
    border: 1px solid #e0b341;
  }

  .red {
    color: #ff7b72;
    border: 1px solid #ff7b72;
  }

  .grey {
    color: #999;
    border: 1px solid #555;
  }
</style>
