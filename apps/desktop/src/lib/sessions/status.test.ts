import { describe, expect, it } from 'vitest';
import { emptyConversation, type Conversation, type Entry } from './conversation.js';
import { needsAttention, statusOf, summaryOf, toneOf, type SessionStatus } from './status.js';

const pendingPermission: Entry = {
  id: 1,
  kind: 'permission',
  toolName: 'Bash',
  input: {},
  permission: { requestId: 'r1', status: 'pending' }
};

const toolAwaitingPermission: Entry = {
  id: 2,
  kind: 'tool',
  toolCallId: 't1',
  name: 'Bash',
  input: {},
  result: null,
  permission: { requestId: 'r2', status: 'pending' }
};

function conversation(change: Partial<Conversation>): Conversation {
  return { ...emptyConversation, ...change };
}

describe('session status', () => {
  it.each<[string, Conversation, SessionStatus]>([
    ['nothing happened yet', emptyConversation, 'starting'],
    ['the agent works', conversation({ state: 'working' }), 'working'],
    ['the agent asks the user', conversation({ state: 'waiting_for_user' }), 'waiting'],
    ['the agent is idle', conversation({ state: 'idle' }), 'idle'],
    [
      'a permission is pending',
      conversation({ state: 'working', entries: [pendingPermission] }),
      'waiting'
    ],
    [
      'a tool waits for a permission',
      conversation({ state: 'working', entries: [toolAwaitingPermission] }),
      'waiting'
    ],
    ['the agent ended', conversation({ outcome: 'ended' }), 'ended'],
    [
      'the agent crashed',
      conversation({ outcome: 'crashed', entries: [pendingPermission] }),
      'failed'
    ]
  ])('is derived when %s', (_, given, expected) => {
    expect(statusOf(given)).toBe(expected);
  });

  it.each<[SessionStatus, ReturnType<typeof toneOf>]>([
    ['working', 'green'],
    ['waiting', 'yellow'],
    ['failed', 'red'],
    ['starting', 'grey'],
    ['idle', 'grey'],
    ['ended', 'grey']
  ])('shows %s as %s', (status, tone) => {
    expect(toneOf(status)).toBe(tone);
  });

  it('asks for attention only when the user must act', () => {
    expect(needsAttention(conversation({ state: 'waiting_for_user' }))).toBe(true);
    expect(needsAttention(conversation({ outcome: 'crashed' }))).toBe(true);
    expect(needsAttention(conversation({ state: 'working' }))).toBe(false);
  });

  it.each<[SessionStatus[], SessionStatus | null]>([
    [[], null],
    [['idle', 'working'], 'working'],
    [['working', 'waiting', 'idle'], 'waiting'],
    [['working', 'failed'], 'failed'],
    [['ended', 'idle'], 'idle'],
    [['ended', 'starting'], 'starting'],
    [['ended'], 'ended']
  ])('sums up the sessions %j of a project as %s', (statuses, summary) => {
    expect(summaryOf(statuses)).toBe(summary);
  });
});
