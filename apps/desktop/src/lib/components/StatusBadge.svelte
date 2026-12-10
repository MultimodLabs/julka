<script lang="ts">
  import { Badge } from '#lib/components/ui/badge/index.js';
  import { toneOf, type SessionStatus, type Tone } from '#lib/sessions/status.js';

  let { status }: { status: SessionStatus } = $props();

  const TONES: Record<Tone, string> = {
    green: 'border-green-500/40 text-green-500',
    yellow: 'border-amber-400/40 text-amber-400',
    red: 'border-destructive/40 text-destructive',
    grey: 'text-muted-foreground'
  };
</script>

<Badge variant="outline" class={TONES[toneOf(status)]}>{status}</Badge>
