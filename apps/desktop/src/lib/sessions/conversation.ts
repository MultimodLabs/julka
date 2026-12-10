import type {
  AgentEvent,
  AgentState,
  ModelChoice,
  Paste,
  PromptOutcome,
  SessionChange,
  SessionOrder
} from '#lib/bindings.js';

export type PermissionStatus = 'pending' | 'allowed' | 'denied' | 'cancelled';

export type Permission = { requestId: string; status: PermissionStatus };

type EntryContent =
  | { kind: 'prompt'; text: string; interrupted: boolean; pastes: readonly Paste[] }
  | { kind: 'text'; text: string }
  | {
      kind: 'tool';
      toolCallId: string;
      name: string;
      input: unknown;
      result: ToolResult | null;
      permission: Permission | null;
    }
  | { kind: 'permission'; toolName: string | null; input: unknown; permission: Permission }
  | { kind: 'notice'; text: string; tone: 'info' | 'error' };

export type ToolResult = { output: string; isError: boolean };

type ToolEntry = Extract<EntryContent, { kind: 'tool' }>;

export type Entry = EntryContent & { id: number };

export type Conversation = {
  entries: readonly Entry[];
  state: AgentState | null;
  outcome: 'running' | 'ended' | 'crashed';
  nextEntryId: number;
  joining: 'text' | 'prompt' | null;
  model: string | null;
  models: readonly ModelChoice[];
  agentSessionId: string | null;
};

export const emptyConversation: Conversation = {
  entries: [],
  state: null,
  outcome: 'running',
  nextEntryId: 1,
  joining: null,
  model: null,
  models: [],
  agentSessionId: null
};

export function withPrompt(conversation: Conversation, text: string): Conversation {
  return {
    ...append(conversation, { kind: 'prompt', text, interrupted: false, pastes: [] }),
    joining: null
  };
}

export function withAnswer(
  conversation: Conversation,
  requestId: string,
  status: 'allowed' | 'denied'
): Conversation {
  return settlePermissions(
    conversation,
    status,
    (permission) => permission.requestId === requestId
  );
}

export function withoutEntry(conversation: Conversation, id: number): Conversation {
  return { ...conversation, entries: conversation.entries.filter((entry) => entry.id !== id) };
}

export function withRetry(conversation: Conversation, requestId: string): Conversation {
  return mapPermissions(conversation, (permission) =>
    permission.requestId === requestId &&
    (permission.status === 'allowed' || permission.status === 'denied')
      ? { ...permission, status: 'pending' }
      : permission
  );
}

export function permissionOf(entry: Entry): Permission | null {
  return entry.kind === 'tool' || entry.kind === 'permission' ? entry.permission : null;
}

export function applyChange(conversation: Conversation, change: SessionChange): Conversation {
  switch (change.type) {
    case 'agent':
      return applyEvent(conversation, change.event);
    case 'unreadable':
      return append(conversation, notice('A line from the agent could not be read', 'error'));
    case 'order_failed':
      return append(retryAnswer(conversation, change.order), notice(change.reason, 'error'));
    case 'ordered':
      return replayOrder(conversation, change.order);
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

function replayOrder(conversation: Conversation, order: SessionOrder): Conversation {
  switch (order.type) {
    case 'send_prompt':
      return withPrompt(conversation, order.text);
    case 'allow':
      return withAnswer(conversation, order.requestId, 'allowed');
    case 'deny':
      return withAnswer(conversation, order.requestId, 'denied');
    default:
      return conversation;
  }
}

function applyEvent(conversation: Conversation, event: AgentEvent): Conversation {
  switch (event.type) {
    case 'state_changed':
      return { ...conversation, state: event.state };
    case 'assistant_text':
      return withChunk(conversation, 'text', event.text);
    case 'user_text':
      return withSaid(conversation, event);
    case 'tool_call':
      return withToolCall(conversation, event.id, (known) => ({
        kind: 'tool',
        toolCallId: event.id,
        name: event.name,
        input: event.input,
        result: known?.result ?? null,
        permission: known?.permission ?? null
      }));
    case 'tool_result':
      return withToolCall(conversation, event.toolCallId, (known) => ({
        kind: 'tool',
        toolCallId: event.toolCallId,
        name: known?.name ?? event.toolCallId,
        input: known?.input ?? null,
        result: { output: event.output, isError: event.isError },
        permission: known?.permission ?? null
      }));
    case 'permission_requested':
      return withPermissionRequest(conversation, event);
    case 'request_cancelled':
      return settlePermissions(
        conversation,
        'cancelled',
        (permission) => permission.requestId === event.requestId
      );
    case 'prompt_completed':
      return append(endTurn(conversation), outcomeNotice(event.outcome, event.costUsd));
    case 'session_started':
      return {
        ...conversation,
        model: event.model,
        models: event.models,
        agentSessionId: event.sessionId
      };
    case 'model_changed':
      return { ...conversation, model: event.model };
    case 'quota':
      return conversation;
  }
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
  return { ...append(endTurn(conversation), last), state: null, outcome };
}

const STOPPED: ToolResult = { output: 'Stopped before it finished', isError: true };

function endTurn(conversation: Conversation): Conversation {
  const settled = settlePermissions(conversation, 'cancelled', () => true);
  const entries = settled.entries.map((entry) =>
    entry.kind === 'tool' && entry.result === null ? { ...entry, result: STOPPED } : entry
  );
  return { ...settled, entries };
}

function settlePermissions(
  conversation: Conversation,
  status: PermissionStatus,
  matches: (permission: Permission) => boolean
): Conversation {
  return mapPermissions(conversation, (permission) =>
    permission.status === 'pending' && matches(permission) ? { ...permission, status } : permission
  );
}

function mapPermissions(
  conversation: Conversation,
  change: (permission: Permission) => Permission
): Conversation {
  const entries = conversation.entries.map((entry) => {
    const permission = permissionOf(entry);
    return permission === null ? entry : { ...entry, permission: change(permission) };
  });
  return { ...conversation, entries };
}

function withPermissionRequest(
  conversation: Conversation,
  request: Extract<AgentEvent, { type: 'permission_requested' }>
): Conversation {
  const permission: Permission = { requestId: request.requestId, status: 'pending' };
  const tool = findTool(conversation, request.toolCallId);
  if (tool !== undefined) {
    return withToolCall(conversation, tool.toolCallId, () => ({ ...tool, permission }));
  }
  return append(conversation, {
    kind: 'permission',
    toolName: request.toolName,
    input: request.input,
    permission
  });
}

function withChunk(conversation: Conversation, kind: 'text', text: string): Conversation {
  const last = conversation.entries.at(-1);
  if (last?.kind !== kind || conversation.joining !== kind) {
    return { ...append(conversation, { kind, text }), joining: kind };
  }
  return withLast(conversation, { ...last, text: last.text + text });
}

function withSaid(
  conversation: Conversation,
  { text, interrupted, pastes }: { text: string; interrupted: boolean; pastes: Paste[] }
): Conversation {
  const last = conversation.entries.at(-1);
  if (last?.kind !== 'prompt' || conversation.joining !== 'prompt') {
    return {
      ...append(conversation, { kind: 'prompt', text, interrupted, pastes }),
      joining: 'prompt'
    };
  }
  return withLast(conversation, {
    ...last,
    text: last.text + text,
    interrupted: last.interrupted || interrupted,
    pastes: [...last.pastes, ...pastes]
  });
}

function withLast(conversation: Conversation, entry: Entry): Conversation {
  return { ...conversation, entries: [...conversation.entries.slice(0, -1), entry] };
}

function withToolCall(
  conversation: Conversation,
  toolCallId: string,
  next: (known: ToolEntry | undefined) => ToolEntry
): Conversation {
  const known = findTool(conversation, toolCallId);
  if (known === undefined) {
    return append(conversation, next(undefined));
  }
  const entries = conversation.entries.map((entry) =>
    entry === known ? { ...next(known), id: known.id } : entry
  );
  return { ...conversation, entries, joining: null };
}

function findTool(
  conversation: Conversation,
  toolCallId: string | null
): (Entry & ToolEntry) | undefined {
  return conversation.entries.find(
    (entry): entry is Entry & ToolEntry => entry.kind === 'tool' && entry.toolCallId === toolCallId
  );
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
