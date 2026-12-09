import type {
  AgentEvent,
  AgentState,
  PromptOutcome,
  SessionChange,
  SessionOrder
} from '#lib/bindings.js';

export type PermissionStatus = 'pending' | 'allowed' | 'denied' | 'cancelled';

type EntryContent =
  | { kind: 'prompt'; text: string }
  | { kind: 'text'; text: string }
  | { kind: 'tool'; toolCallId: string; name: string; input: unknown }
  | { kind: 'result'; toolCallId: string; output: string; isError: boolean }
  | {
      kind: 'permission';
      requestId: string;
      toolName: string | null;
      input: unknown;
      status: PermissionStatus;
    }
  | { kind: 'notice'; text: string; tone: 'info' | 'error' };

export type Entry = EntryContent & { id: number };

export type Conversation = {
  entries: readonly Entry[];
  state: AgentState | null;
  outcome: 'running' | 'ended' | 'crashed';
  nextEntryId: number;
  joinsText: boolean;
};

export const emptyConversation: Conversation = {
  entries: [],
  state: null,
  outcome: 'running',
  nextEntryId: 1,
  joinsText: false
};

export function withPrompt(conversation: Conversation, text: string): Conversation {
  return append(conversation, { kind: 'prompt', text });
}

export function withAnswer(
  conversation: Conversation,
  requestId: string,
  status: 'allowed' | 'denied'
): Conversation {
  return settlePermissions(conversation, status, (entry) => entry.requestId === requestId);
}

export function withoutEntry(conversation: Conversation, id: number): Conversation {
  return { ...conversation, entries: conversation.entries.filter((entry) => entry.id !== id) };
}

export function withRetry(conversation: Conversation, requestId: string): Conversation {
  const entries = conversation.entries.map((entry) =>
    entry.kind === 'permission' &&
    entry.requestId === requestId &&
    (entry.status === 'allowed' || entry.status === 'denied')
      ? { ...entry, status: 'pending' as const }
      : entry
  );
  return { ...conversation, entries };
}

export function applyChange(conversation: Conversation, change: SessionChange): Conversation {
  switch (change.type) {
    case 'agent':
      return applyEvent(conversation, change.event);
    case 'unreadable':
      return append(conversation, notice('A line from the agent could not be read', 'error'));
    case 'order_failed':
      return append(retryAnswer(conversation, change.order), notice(change.reason, 'error'));
    case 'crashed':
      return close(
        conversation,
        'crashed',
        notice([change.reason, ...change.errorOutput].join('\n'), 'error')
      );
    case 'ended':
      return close(conversation, 'ended', notice('The agent has stopped', 'info'));
  }
}

function applyEvent(conversation: Conversation, event: AgentEvent): Conversation {
  switch (event.type) {
    case 'state_changed':
      return { ...conversation, state: event.state };
    case 'assistant_text':
      return withText(conversation, event.text);
    case 'tool_call':
      return withToolCall(conversation, {
        kind: 'tool',
        toolCallId: event.id,
        name: event.name,
        input: event.input
      });
    case 'tool_result':
      return append(conversation, {
        kind: 'result',
        toolCallId: event.toolCallId,
        output: event.output,
        isError: event.isError
      });
    case 'permission_requested':
      return append(conversation, {
        kind: 'permission',
        requestId: event.requestId,
        toolName: event.toolName,
        input: event.input,
        status: 'pending'
      });
    case 'request_cancelled':
      return settlePermissions(
        conversation,
        'cancelled',
        (entry) => entry.requestId === event.requestId
      );
    case 'prompt_completed':
      return append(
        settlePermissions(conversation, 'cancelled', () => true),
        outcomeNotice(event.outcome, event.costUsd)
      );
    case 'from_subagent':
      return asksForAnAnswer(event.event) ? applyEvent(conversation, event.event) : conversation;
    case 'session_started':
    case 'quota':
    case 'unsupported_request':
      return conversation;
  }
}

function asksForAnAnswer(event: AgentEvent): boolean {
  return event.type === 'permission_requested' || event.type === 'request_cancelled';
}

function retryAnswer(conversation: Conversation, order: SessionOrder): Conversation {
  return order.type === 'allow' || order.type === 'deny'
    ? withRetry(conversation, order.requestId)
    : conversation;
}

function outcomeNotice(outcome: PromptOutcome, costUsd: number | null): EntryContent {
  if (outcome.type === 'failed') {
    return notice(`Failed: ${outcome.message ?? outcome.reason.type}`, 'error');
  }
  const cost = costUsd === null ? '' : ` ($${costUsd.toFixed(4)})`;
  const ending = outcome.type === 'cancelled' ? 'Stopped' : 'Done';
  return notice(`${ending}${cost}`, 'info');
}

function close(
  conversation: Conversation,
  outcome: 'ended' | 'crashed',
  last: EntryContent
): Conversation {
  const settled = settlePermissions(conversation, 'cancelled', () => true);
  return { ...append(settled, last), state: null, outcome };
}

function settlePermissions(
  conversation: Conversation,
  status: PermissionStatus,
  matches: (entry: Extract<Entry, { kind: 'permission' }>) => boolean
): Conversation {
  const entries = conversation.entries.map((entry) =>
    entry.kind === 'permission' && entry.status === 'pending' && matches(entry)
      ? { ...entry, status }
      : entry
  );
  return { ...conversation, entries };
}

function withText(conversation: Conversation, text: string): Conversation {
  const last = conversation.entries.at(-1);
  if (last?.kind !== 'text' || !conversation.joinsText) {
    return { ...append(conversation, { kind: 'text', text }), joinsText: true };
  }
  const joined = { ...last, text: last.text + text };
  return { ...conversation, entries: [...conversation.entries.slice(0, -1), joined] };
}

function withToolCall(
  conversation: Conversation,
  call: Extract<EntryContent, { kind: 'tool' }>
): Conversation {
  const known = conversation.entries.some(
    (entry) => entry.kind === 'tool' && entry.toolCallId === call.toolCallId
  );
  if (!known) {
    return append(conversation, call);
  }
  const entries = conversation.entries.map((entry) =>
    entry.kind === 'tool' && entry.toolCallId === call.toolCallId
      ? { ...call, id: entry.id }
      : entry
  );
  return { ...conversation, entries, joinsText: false };
}

function append(conversation: Conversation, content: EntryContent): Conversation {
  const entry = { ...content, id: conversation.nextEntryId };
  return {
    ...conversation,
    entries: [...conversation.entries, entry],
    nextEntryId: conversation.nextEntryId + 1
  };
}

function notice(text: string, tone: 'info' | 'error'): EntryContent {
  return { kind: 'notice', text, tone };
}
