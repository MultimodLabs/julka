import { describe, expect, it } from 'vitest';
import { FakeBackend } from '#lib/backend/fake-backend.js';
import { Session } from './session.svelte.js';

function setup() {
  const backend = new FakeBackend();
  const session = new Session(7, '/repo', backend);
  return { backend, session };
}

describe('session', () => {
  it('is a new session until something is asked', () => {
    const { session } = setup();

    expect(session.title).toBe('New session');
  });

  it('is titled by its first prompt', async () => {
    const { session } = setup();
    session.draft = 'Fix the checkout';
    await session.send();
    session.draft = 'And the tests';
    await session.send();

    expect(session.title).toBe('Fix the checkout');
  });

  it('is titled by what was typed in its first prompt, not by what was pasted', () => {
    const { session } = setup();
    session.apply({
      type: 'agent',
      event: {
        type: 'user_text',
        text: '',
        interrupted: false,
        pastes: [{ content: 'log', lines: 1 }]
      }
    });

    expect(session.title).toBe('New session');
  });

  it('keeps the title of the session it resumes', () => {
    const resumed = new Session(8, '/repo', new FakeBackend(), {
      id: 's-old',
      cwd: '/repo',
      title: 'Fix the build',
      updatedAt: null
    });

    expect(resumed.title).toBe('Fix the build');
    expect(resumed.agentSessionId).toBe('s-old');
  });

  it('is known by the session it resumed even if the agent names it again', () => {
    const resumed = new Session(8, '/repo', new FakeBackend(), {
      id: 's-old',
      cwd: '/repo',
      title: null,
      updatedAt: null
    });

    resumed.apply({
      type: 'agent',
      event: { type: 'session_started', sessionId: 's-renamed', model: '', models: [] }
    });

    expect(resumed.runs('s-old')).toBe(true);
    expect(resumed.runs('s-renamed')).toBe(true);
    expect(resumed.runs('s-other')).toBe(false);
  });

  it('knows the agent session it runs once the agent says so', () => {
    const { session } = setup();

    session.apply({
      type: 'agent',
      event: { type: 'session_started', sessionId: 's-new', model: 'opus', models: [] }
    });

    expect(session.agentSessionId).toBe('s-new');
  });

  it('sends a prompt only once while it is being sent', async () => {
    const { backend, session } = setup();
    session.draft = 'Fix the build';

    const first = session.send();
    expect(session.sending).toBe(true);
    await session.send();
    await first;

    expect(backend.orders).toEqual([
      { session: 7, order: { type: 'send_prompt', text: 'Fix the build' } }
    ]);
    expect(session.sending).toBe(false);
  });

  it('sends a prompt and shows it', async () => {
    const { backend, session } = setup();
    session.draft = '  hello  ';

    await session.send();

    expect(session.conversation.entries).toMatchObject([{ kind: 'prompt', text: 'hello' }]);
    expect(backend.orders).toEqual([{ session: 7, order: { type: 'send_prompt', text: 'hello' } }]);
  });

  it('shows the prompt before the agent starts answering it', async () => {
    const { session } = setup();
    session.draft = 'hello';

    const sending = session.send();
    session.apply({ type: 'agent', event: { type: 'assistant_text', text: 'Hi.' } });
    await sending;

    expect(session.conversation.entries).toMatchObject([
      { kind: 'prompt', text: 'hello' },
      { kind: 'text', text: 'Hi.' }
    ]);
  });

  it('ignores a blank prompt', async () => {
    const { backend, session } = setup();
    session.draft = '   ';

    await session.send();

    expect(backend.orders).toEqual([]);
    expect(session.conversation.entries).toMatchObject([]);
  });

  it('asks the agent to switch model', async () => {
    const { backend, session } = setup();

    await session.chooseModel('haiku');

    expect(backend.orders).toEqual([
      { session: 7, order: { type: 'choose_model', model: 'haiku' } }
    ]);
  });

  it('allows a pending permission', async () => {
    const { backend, session } = setup();
    session.apply({
      type: 'agent',
      event: {
        type: 'permission_requested',
        requestId: 'r1',
        toolCallId: null,
        toolName: 'Bash',
        input: {},
        description: null
      }
    });

    await session.allow('r1');

    expect(session.conversation.entries[0]).toMatchObject({ permission: { status: 'allowed' } });
    expect(backend.orders[0].order).toEqual({ type: 'allow', requestId: 'r1' });
  });

  it('denies a permission with a reason', async () => {
    const { backend, session } = setup();

    await session.deny('r1');

    expect(backend.orders[0].order).toEqual({
      type: 'deny',
      requestId: 'r1',
      message: 'Denied from Julka'
    });
  });

  it('stops the agent', async () => {
    const { backend, session } = setup();

    await session.stop();

    expect(backend.orders[0].order).toEqual({ type: 'stop' });
  });

  it('keeps the reason of an order that could not be sent', async () => {
    const { backend, session } = setup();
    backend.failure = 'no running session with id 7';

    await session.stop();

    expect(session.failure).toBe('no running session with id 7');
  });

  it('forgets an old failure once an order goes through', async () => {
    const { backend, session } = setup();
    backend.failure = 'busy';
    await session.stop();
    backend.failure = null;

    await session.stop();

    expect(session.failure).toBeNull();
  });

  it('clears the draft once the prompt is sent', async () => {
    const { session } = setup();
    session.draft = 'hello';

    await session.send();

    expect(session.draft).toBe('');
  });

  it('keeps what was typed while the prompt was being sent', async () => {
    const { session } = setup();
    session.draft = 'hello';

    const sending = session.send();
    session.draft = 'next question';
    await sending;

    expect(session.draft).toBe('next question');
  });

  it('keeps the draft when the prompt could not be sent', async () => {
    const { backend, session } = setup();
    session.draft = 'hello';
    backend.failure = 'input closed';

    await session.send();

    expect(session.draft).toBe('hello');
    expect(session.conversation.entries).toMatchObject([]);
  });

  it('asks again for a permission whose answer could not be sent', async () => {
    const { backend, session } = setup();
    session.apply({
      type: 'agent',
      event: {
        type: 'permission_requested',
        requestId: 'r1',
        toolCallId: null,
        toolName: 'Bash',
        input: {},
        description: null
      }
    });
    backend.failure = 'no running session with id 7';

    await session.allow('r1');

    expect(session.conversation.entries[0]).toMatchObject({ permission: { status: 'pending' } });
  });

  it('tells whether the agent could be stopped', async () => {
    const { backend, session } = setup();

    expect(await session.stop()).toBe(true);
    backend.failure = 'busy';
    expect(await session.stop()).toBe(false);
  });

  it('is untouched until the user does something in it', () => {
    const { session } = setup();

    expect(session.touched).toBe(false);
  });

  it('is touched once something is typed', () => {
    const { session } = setup();
    session.draft = 'Go on';

    expect(session.touched).toBe(true);
  });

  it('is touched once a prompt is sent', async () => {
    const { session } = setup();
    session.draft = 'Go on';
    await session.send();

    expect(session.touched).toBe(true);
  });

  it('is touched once a model is chosen', async () => {
    const { session } = setup();
    await session.chooseModel('opus');

    expect(session.touched).toBe(true);
  });

  it('is touched once a permission is answered', async () => {
    const { session } = setup();
    await session.deny('r-1');

    expect(session.touched).toBe(true);
  });

  it('derives its status from what the agent reports', () => {
    const { session } = setup();

    session.apply({ type: 'agent', event: { type: 'state_changed', state: 'working' } });

    expect(session.status).toBe('working');
  });
});
