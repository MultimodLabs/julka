import { permissionOf, type Conversation } from './conversation.js';

export type SessionStatus = 'starting' | 'working' | 'waiting' | 'idle' | 'ended' | 'failed';

export type Tone = 'green' | 'yellow' | 'red' | 'grey';

export function statusOf(conversation: Conversation): SessionStatus {
  if (conversation.outcome === 'crashed') return 'failed';
  if (conversation.outcome === 'ended') return 'ended';
  if (hasPendingPermission(conversation)) return 'waiting';
  switch (conversation.state) {
    case 'working':
      return 'working';
    case 'waiting_for_user':
      return 'waiting';
    case 'idle':
      return 'idle';
    case null:
      return 'starting';
  }
}

export function toneOf(status: SessionStatus): Tone {
  switch (status) {
    case 'working':
      return 'green';
    case 'waiting':
      return 'yellow';
    case 'failed':
      return 'red';
    case 'starting':
    case 'idle':
    case 'ended':
      return 'grey';
  }
}

export function needsAttention(conversation: Conversation): boolean {
  const status = statusOf(conversation);
  return status === 'waiting' || status === 'failed';
}

function hasPendingPermission(conversation: Conversation): boolean {
  return conversation.entries.some((entry) => permissionOf(entry)?.status === 'pending');
}

const URGENCY: readonly SessionStatus[] = [
  'failed',
  'waiting',
  'working',
  'starting',
  'idle',
  'ended'
];

export function summaryOf(statuses: readonly SessionStatus[]): SessionStatus | null {
  return URGENCY.find((status) => statuses.includes(status)) ?? null;
}
