import { describe, expect, it } from 'vitest';
import type { AgentEvent, Paste, SessionChange } from '#lib/bindings.js';
import {
  applyChange,
  emptyConversation,
  withAnswer,
  withPrompt,
  withRetry,
  withoutEntry,
  type Conversation
} from './conversation.js';

function agent(event: AgentEvent): SessionChange {
  return { type: 'agent', event };
}

function said(
  text: string,
  { interrupted = false, pastes = [] }: { interrupted?: boolean; pastes?: Paste[] } = {}
): SessionChange {
  return agent({ type: 'user_text', text, interrupted, pastes });
}

function after(...changes: SessionChange[]): Conversation {
  return changes.reduce(applyChange, emptyConversation);
}

const permission: SessionChange = agent({
  type: 'permission_requested',
  requestId: 'r1',
  toolCallId: 't1',
  toolName: 'Bash',
  input: { command: 'touch a' },
  description: null
});

describe('conversation', () => {
  it('knows the model of the session and the ones it can switch to', () => {
    const models = [
      { id: 'opus', name: 'Opus' },
      { id: 'haiku', name: 'Haiku' }
    ];

    const started = after(
      agent({ type: 'session_started', sessionId: 's', model: 'opus', models })
    );

    expect(started).toMatchObject({ model: 'opus', models, entries: [] });
  });

  it('follows the model the agent switched to', () => {
    const switched = after(
      agent({ type: 'session_started', sessionId: 's', model: 'opus', models: [] }),
      agent({ type: 'model_changed', model: 'haiku' })
    );

    expect(switched.model).toBe('haiku');
  });

  it('starts empty and running', () => {
    expect(emptyConversation).toMatchObject({ entries: [], state: null, outcome: 'running' });
  });

  it('gives every entry its own id, kept when the entry changes', () => {
    const asked = withPrompt(after(permission), 'go on');
    const answered = withAnswer(asked, 'r1', 'allowed');

    const ids = answered.entries.map((entry) => entry.id);
    expect(new Set(ids).size).toBe(2);
    expect(ids).toEqual(asked.entries.map((entry) => entry.id));
  });

  it('keeps what the user asked', () => {
    expect(withPrompt(emptyConversation, 'hello').entries).toMatchObject([
      { kind: 'prompt', text: 'hello' }
    ]);
  });

  it('follows the agent state', () => {
    expect(after(agent({ type: 'state_changed', state: 'working' })).state).toBe('working');
  });

  it('shows what the agent says', () => {
    expect(after(agent({ type: 'assistant_text', text: 'Done.' })).entries).toMatchObject([
      { kind: 'text', text: 'Done.' }
    ]);
  });

  it('joins the interruption, the text and the pastes of one message said in pieces', () => {
    const paste = { content: 'Node.js v26', lines: 1 };
    const replayed = after(
      said('', { interrupted: true }),
      said('regarde'),
      said('', { pastes: [paste] })
    );

    expect(replayed.entries).toMatchObject([
      { kind: 'prompt', text: 'regarde', interrupted: true, pastes: [paste] }
    ]);
  });

  it('marks a prompt the user sends as neither interrupted nor pasted', () => {
    expect(withPrompt(emptyConversation, 'Again').entries).toMatchObject([
      { kind: 'prompt', text: 'Again', interrupted: false, pastes: [] }
    ]);
  });

  it('rebuilds what the user asked from the orders kept by the backend', () => {
    const rebuilt = after(
      { type: 'ordered', order: { type: 'send_prompt', text: 'Fix the build' } },
      permission,
      { type: 'ordered', order: { type: 'allow', requestId: 'r1' } },
      { type: 'ordered', order: { type: 'choose_model', model: 'haiku' } }
    );

    expect(rebuilt.entries).toMatchObject([
      { kind: 'prompt', text: 'Fix the build' },
      { kind: 'permission', permission: { requestId: 'r1', status: 'allowed' } }
    ]);
  });

  it('joins what the user said in pieces in an earlier turn', () => {
    const replayed = after(said('Fix '), said('the build'));

    expect(replayed.entries).toMatchObject([{ kind: 'prompt', text: 'Fix the build' }]);
  });

  it('keeps a prompt the user sends apart from the one before', () => {
    const asked = withPrompt(after(said('Fix the build')), 'Again');

    expect(asked.entries).toMatchObject([
      { kind: 'prompt', text: 'Fix the build' },
      { kind: 'prompt', text: 'Again' }
    ]);
  });

  it('shows what the user said in an earlier turn', () => {
    const replayed = after(said('Fix the build'), agent({ type: 'assistant_text', text: 'Done.' }));

    expect(replayed.entries).toMatchObject([
      { kind: 'prompt', text: 'Fix the build' },
      { kind: 'text', text: 'Done.' }
    ]);
  });

  it('joins what the agent says in pieces', () => {
    const conversation = after(
      agent({ type: 'assistant_text', text: 'Do' }),
      agent({ type: 'assistant_text', text: 'ne.' })
    );

    expect(conversation.entries).toMatchObject([{ kind: 'text', text: 'Done.' }]);
  });

  it('starts a new text once the agent did something else', () => {
    const conversation = after(
      agent({ type: 'assistant_text', text: 'Reading.' }),
      agent({ type: 'tool_call', id: 't1', name: 'Read', input: {} }),
      agent({ type: 'assistant_text', text: 'Done.' })
    );

    expect(conversation.entries).toMatchObject([
      { kind: 'text', text: 'Reading.' },
      { kind: 'tool' },
      { kind: 'text', text: 'Done.' }
    ]);
  });

  it('starts a new text after a tool call was updated', () => {
    const conversation = after(
      agent({ type: 'tool_call', id: 't1', name: 'Write', input: {} }),
      agent({ type: 'assistant_text', text: 'Writing.' }),
      agent({ type: 'tool_call', id: 't1', name: 'Write', input: { file: 'a' } }),
      agent({ type: 'assistant_text', text: 'Done.' })
    );

    expect(conversation.entries).toMatchObject([
      { kind: 'tool' },
      { kind: 'text', text: 'Writing.' },
      { kind: 'text', text: 'Done.' }
    ]);
  });

  it('keeps joining text across events that show nothing', () => {
    const conversation = after(
      agent({ type: 'assistant_text', text: 'Do' }),
      agent({ type: 'quota', windows: [] }),
      agent({ type: 'assistant_text', text: 'ne.' })
    );

    expect(conversation.entries).toMatchObject([{ kind: 'text', text: 'Done.' }]);
  });

  it('can take back an entry', () => {
    const asked = withPrompt(emptyConversation, 'hello');

    expect(withoutEntry(asked, asked.entries[0].id).entries).toEqual([]);
  });

  it('updates a tool call in place as its input arrives', () => {
    const conversation = after(
      agent({ type: 'tool_call', id: 't1', name: 'Write', input: {} }),
      agent({ type: 'assistant_text', text: 'Writing.' }),
      agent({ type: 'tool_call', id: 't1', name: 'Write', input: { file: 'a' } })
    );

    expect(conversation.entries).toMatchObject([
      { id: 1, kind: 'tool', toolCallId: 't1', name: 'Write', input: { file: 'a' } },
      { kind: 'text', text: 'Writing.' }
    ]);
  });

  it('shows a tool still running without a result', () => {
    const conversation = after(
      agent({ type: 'tool_call', id: 't1', name: 'Read', input: { file: 'a' } })
    );

    expect(conversation.entries).toEqual([
      {
        id: 1,
        kind: 'tool',
        toolCallId: 't1',
        name: 'Read',
        input: { file: 'a' },
        result: null,
        permission: null
      }
    ]);
  });

  it('shows the result of a tool on the tool itself', () => {
    const conversation = after(
      agent({ type: 'tool_call', id: 't1', name: 'Read', input: { file: 'a' } }),
      agent({ type: 'assistant_text', text: 'Reading.' }),
      agent({ type: 'tool_result', toolCallId: 't1', output: 'hello', isError: true })
    );

    expect(conversation.entries).toMatchObject([
      { kind: 'tool', toolCallId: 't1', result: { output: 'hello', isError: true } },
      { kind: 'text', text: 'Reading.' }
    ]);
  });

  it('keeps the result of a tool whose input arrives late', () => {
    const conversation = after(
      agent({ type: 'tool_call', id: 't1', name: 'Write', input: {} }),
      agent({ type: 'tool_result', toolCallId: 't1', output: 'done', isError: false }),
      agent({ type: 'tool_call', id: 't1', name: 'Write', input: { file: 'a' } })
    );

    expect(conversation.entries).toMatchObject([
      { kind: 'tool', input: { file: 'a' }, result: { output: 'done', isError: false } }
    ]);
  });

  it('marks the tools left running when the turn ends as stopped', () => {
    const stopped = { output: 'Stopped before it finished', isError: true };
    const running = agent({ type: 'tool_call', id: 't1', name: 'Bash', input: {} });

    expect(
      after(
        running,
        agent({ type: 'prompt_completed', outcome: { type: 'cancelled' }, costUsd: null })
      ).entries[0]
    ).toMatchObject({ result: stopped });
    expect(after(running, { type: 'ended', errorOutput: [] }).entries[0]).toMatchObject({
      result: stopped
    });
  });

  it('keeps the result of the tools that finished when the turn ends', () => {
    const conversation = after(
      agent({ type: 'tool_call', id: 't1', name: 'Bash', input: {} }),
      agent({ type: 'tool_result', toolCallId: 't1', output: 'ok', isError: false }),
      agent({ type: 'prompt_completed', outcome: { type: 'completed' }, costUsd: null })
    );

    expect(conversation.entries[0]).toMatchObject({ result: { output: 'ok', isError: false } });
  });

  it('shows the result of a tool it never saw starting', () => {
    const conversation = after(
      agent({ type: 'tool_result', toolCallId: 't9', output: 'done', isError: false })
    );

    expect(conversation.entries).toMatchObject([
      { kind: 'tool', toolCallId: 't9', name: 't9', input: null, result: { output: 'done' } }
    ]);
  });

  it('shows a permission request as pending', () => {
    expect(after(permission).entries).toMatchObject([
      {
        kind: 'permission',
        toolName: 'Bash',
        input: { command: 'touch a' },
        permission: { requestId: 'r1', status: 'pending' }
      }
    ]);
  });

  it('asks for a permission on the tool it is about', () => {
    const conversation = after(
      agent({ type: 'tool_call', id: 't1', name: 'Bash', input: { command: 'touch a' } }),
      permission
    );

    expect(conversation.entries).toEqual([
      {
        id: 1,
        kind: 'tool',
        toolCallId: 't1',
        name: 'Bash',
        input: { command: 'touch a' },
        result: null,
        permission: { requestId: 'r1', status: 'pending' }
      }
    ]);
  });

  it('records the answer given on a tool', () => {
    const asked = after(
      agent({ type: 'tool_call', id: 't1', name: 'Bash', input: {} }),
      permission
    );

    expect(withAnswer(asked, 'r1', 'allowed').entries[0]).toMatchObject({
      permission: { status: 'allowed' }
    });
  });

  it('records the answer given to a permission', () => {
    expect(withAnswer(after(permission), 'r1', 'denied').entries[0]).toMatchObject({
      permission: { status: 'denied' }
    });
  });

  it('marks a permission the agent cancelled', () => {
    const conversation = after(permission, agent({ type: 'request_cancelled', requestId: 'r1' }));

    expect(conversation.entries[0]).toMatchObject({ permission: { status: 'cancelled' } });
  });

  it('leaves an answered permission alone when it is cancelled later', () => {
    const answered = withAnswer(after(permission), 'r1', 'allowed');

    expect(
      applyChange(answered, agent({ type: 'request_cancelled', requestId: 'r1' })).entries[0]
    ).toMatchObject({ permission: { status: 'allowed' } });
  });

  it('notes a completed prompt with its cost', () => {
    const completed = agent({
      type: 'prompt_completed',
      outcome: { type: 'completed' },
      costUsd: 0.0123
    });

    expect(after(completed).entries).toMatchObject([
      { kind: 'notice', text: 'Done ($0.0123)', tone: 'info' }
    ]);
  });

  it('notes a cancelled prompt as stopped', () => {
    const cancelled = agent({
      type: 'prompt_completed',
      outcome: { type: 'cancelled' },
      costUsd: 0.0123
    });

    expect(after(cancelled).entries).toMatchObject([
      { kind: 'notice', text: 'Stopped ($0.0123)', tone: 'info' }
    ]);
  });

  it('notes a failed prompt with its message', () => {
    const failed = agent({
      type: 'prompt_completed',
      outcome: { type: 'failed', reason: { type: 'api' }, message: 'Not logged in' },
      costUsd: null
    });

    expect(after(failed).entries).toMatchObject([
      { kind: 'notice', text: 'Failed: Not logged in', tone: 'error' }
    ]);
  });

  it('notes a failed prompt without a message', () => {
    const failed = agent({
      type: 'prompt_completed',
      outcome: { type: 'failed', reason: { type: 'max_turns' }, message: null },
      costUsd: null
    });

    expect(after(failed).entries[0]).toMatchObject({ text: 'Failed: max_turns' });
  });

  it('forgets the permissions left unanswered when the prompt completes', () => {
    const conversation = after(
      permission,
      agent({ type: 'prompt_completed', outcome: { type: 'completed' }, costUsd: null })
    );

    expect(conversation.entries[0]).toMatchObject({ permission: { status: 'cancelled' } });
  });

  it('asks again for a permission whose answer could not be sent', () => {
    const answered = withAnswer(after(permission), 'r1', 'allowed');

    const failed = applyChange(answered, {
      type: 'order_failed',
      order: { type: 'allow', requestId: 'r1' },
      reason: 'input closed'
    });

    expect(failed.entries[0]).toMatchObject({ permission: { status: 'pending' } });
  });

  it('asks again for a permission whose answer was refused right away', () => {
    const answered = withAnswer(after(permission), 'r1', 'denied');

    expect(withRetry(answered, 'r1').entries[0]).toMatchObject({
      permission: { status: 'pending' }
    });
  });

  it('ignores the events it does not show', () => {
    const ignored = after(agent({ type: 'quota', windows: [] }));

    expect(ignored).toEqual(emptyConversation);
  });

  it('reports a line it could not read', () => {
    const unreadable = after({
      type: 'unreadable',
      error: { type: 'invalid_json', reason: 'eof', lineStart: '{' }
    });

    expect(unreadable.entries[0]).toMatchObject({ kind: 'notice', tone: 'error' });
  });

  it('reports an order that failed', () => {
    const failed = after({
      type: 'order_failed',
      order: { type: 'stop' },
      reason: 'input closed'
    });

    expect(failed.entries).toMatchObject([{ kind: 'notice', text: 'input closed', tone: 'error' }]);
  });

  it('ends quietly when the agent stops without errors', () => {
    const ended = after(permission, { type: 'ended', errorOutput: [] });

    expect(ended.outcome).toBe('ended');
    expect(ended.state).toBeNull();
    expect(ended.entries).toMatchObject([
      expect.objectContaining({ permission: { requestId: 'r1', status: 'cancelled' } }),
      { kind: 'notice', text: 'The agent has stopped', tone: 'info' }
    ]);
  });

  it('keeps the agent logs out of a normal end', () => {
    const ended = after({ type: 'ended', errorOutput: ['[session/create] phase=settings'] });

    expect(ended.entries).toMatchObject([
      { kind: 'notice', text: 'The agent has stopped', tone: 'info' }
    ]);
  });

  it('shows why the agent crashed', () => {
    const crashed = after({ type: 'crashed', reason: 'pipe broke', errorOutput: ['boom'] });

    expect(crashed.outcome).toBe('crashed');
    expect(crashed.entries).toMatchObject([
      { kind: 'notice', text: 'pipe broke\nboom', tone: 'error' }
    ]);
  });
});
