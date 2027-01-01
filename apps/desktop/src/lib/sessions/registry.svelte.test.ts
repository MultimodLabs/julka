import { describe, expect, it } from 'vitest';
import { FakeBackend } from '#lib/backend/fake-backend.js';
import type { PastSession } from '#lib/bindings.js';
import { randomSessionId, SessionRegistry } from './registry.svelte.js';
import type { Session } from './session.svelte.js';

function setup() {
  const backend = new FakeBackend();
  let next = 0;
  const registry = new SessionRegistry(backend, () => ++next);
  return { backend, registry };
}

async function start(
  registry: SessionRegistry,
  workingDir: string,
  resumed: PastSession | null = null
): Promise<Session> {
  const session = registry.create(workingDir, resumed);
  await registry.begin(session);
  return session;
}

describe('session registry', () => {
  it('resumes an earlier session of a folder', async () => {
    const { backend, registry } = setup();

    await start(registry, '/repo', {
      id: 's-old',
      cwd: '/repo',
      title: 'Fix the build',
      updatedAt: null
    });

    expect(backend.started).toEqual([{ session: 1, workingDir: '/repo', resume: 's-old' }]);
  });

  it('starts a session in a folder under a new id', async () => {
    const { backend, registry } = setup();

    const session = await start(registry, '/repo');

    expect(backend.started).toEqual([{ session: 1, workingDir: '/repo', resume: null }]);
    expect(registry.sessions.get(1)).toBe(session);
  });

  it('routes the updates of a batch to their sessions in order', async () => {
    const { backend, registry } = setup();
    await registry.connect();
    const first = await start(registry, '/a');
    const second = await start(registry, '/b');

    backend.publish(
      {
        session: 1,
        seq: 1,
        change: { type: 'agent', event: { type: 'assistant_text', text: 'a' } }
      },
      {
        session: 2,
        seq: 1,
        change: { type: 'agent', event: { type: 'assistant_text', text: 'x' } }
      },
      {
        session: 1,
        seq: 2,
        change: { type: 'agent', event: { type: 'assistant_text', text: 'b' } }
      },
      {
        session: 1,
        seq: 2,
        change: { type: 'agent', event: { type: 'assistant_text', text: 'c' } }
      }
    );

    expect(first.conversation.entries).toMatchObject([{ kind: 'text', text: 'ab' }]);
    expect(second.conversation.entries).toMatchObject([{ kind: 'text', text: 'x' }]);
  });

  it('routes each update to its own session', async () => {
    const { backend, registry } = setup();
    await registry.connect();
    const first = await start(registry, '/a');
    const second = await start(registry, '/b');

    backend.publish({
      session: 2,
      change: { type: 'agent', event: { type: 'assistant_text', text: 'hi' } }
    });

    expect(first.conversation.entries).toMatchObject([]);
    expect(second.conversation.entries).toMatchObject([{ kind: 'text', text: 'hi' }]);
  });

  it('ignores updates for a session it does not know', async () => {
    const { backend, registry } = setup();
    await registry.connect();

    backend.publish({ session: 9, change: { type: 'ended', errorOutput: [] } });

    expect(registry.sessions.size).toBe(0);
  });

  it('keeps updates that arrive while the session is starting', async () => {
    const { backend, registry } = setup();
    await registry.connect();

    const starting = start(registry, '/repo');
    backend.publish({
      session: 1,
      change: { type: 'agent', event: { type: 'state_changed', state: 'working' } }
    });
    const session = await starting;

    expect(session.status).toBe('working');
  });

  it('refuses an id already in use without touching the running session', async () => {
    const backend = new FakeBackend();
    const registry = new SessionRegistry(backend, () => 1);
    const running = await start(registry, '/a');

    expect(() => registry.create('/b')).toThrow('session 1 is already running');
    expect(registry.sessions.get(1)).toBe(running);
    expect(backend.started).toHaveLength(1);
  });

  it('forgets a session that could not start', async () => {
    const { backend, registry } = setup();
    backend.failure = 'claude not found';

    await expect(start(registry, '/repo')).rejects.toThrow('claude not found');
    expect(registry.sessions.size).toBe(0);
  });

  it('knows a created session before Claude starts it', async () => {
    const { backend, registry } = setup();

    const session = registry.create('/repo');

    expect(registry.sessions.get(1)).toBe(session);
    expect(backend.started).toEqual([]);
    await registry.begin(session);
    expect(backend.started).toEqual([{ session: 1, workingDir: '/repo', resume: null }]);
  });

  it('tells the backend which project a session belongs to', async () => {
    const { backend, registry } = setup();

    await registry.begin(registry.create('/repo/worktrees/56064', null, '/repo'));

    expect(backend.projects).toEqual(['/repo']);
  });

  it('takes back the sessions still running with what they published', async () => {
    const { backend, registry } = setup();
    backend.running = [
      {
        id: 4,
        project: '/repo',
        workingDir: '/repo/worktrees/56064',
        resumed: 's-old',
        owner: null,
        changes: [
          {
            type: 'agent',
            event: { type: 'session_started', sessionId: 's-old', model: 'opus', models: [] }
          },
          { type: 'agent', event: { type: 'state_changed', state: 'idle' } }
        ],
        seq: 2
      }
    ];

    const [session] = await registry.adoptRunning();

    expect(registry.sessions.get(4)).toBe(session);
    expect(session.project).toBe('/repo');
    expect(session.workingDir).toBe('/repo/worktrees/56064');
    expect(session.status).toBe('idle');
    expect(session.runs('s-old')).toBe(true);
  });

  it('ignores the updates of a session it already took back', async () => {
    const { backend, registry } = setup();
    backend.running = [
      {
        id: 4,
        project: '/repo',
        workingDir: '/repo',
        resumed: null,
        owner: null,
        changes: [],
        seq: 2
      }
    ];
    await registry.connect();
    const [session] = await registry.adoptRunning();
    const said = (text: string, seq: number) =>
      backend.publish({
        session: 4,
        seq,
        change: { type: 'agent', event: { type: 'assistant_text', text } }
      });

    said('already seen', 2);
    said('new', 3);

    expect(session.conversation.entries).toMatchObject([{ kind: 'text', text: 'new' }]);
  });

  it('applies the updates that arrived while it was taking a session back', async () => {
    const { backend, registry } = setup();
    backend.running = [
      {
        id: 4,
        project: '/repo',
        workingDir: '/repo',
        resumed: null,
        owner: null,
        changes: [],
        seq: 2
      }
    ];
    await registry.connect();
    const said = (text: string, seq: number) =>
      backend.publish({
        session: 4,
        seq,
        change: { type: 'agent', event: { type: 'assistant_text', text } }
      });

    said('already kept', 2);
    said('late', 3);
    const [session] = await registry.adoptRunning();

    expect(session.conversation.entries).toMatchObject([{ kind: 'text', text: 'late' }]);
  });

  it('never goes back on the updates it has seen', async () => {
    const { backend, registry } = setup();
    backend.running = [
      {
        id: 4,
        project: '/repo',
        workingDir: '/repo',
        resumed: null,
        owner: null,
        changes: [],
        seq: 2
      }
    ];
    await registry.connect();
    const [session] = await registry.adoptRunning();
    const said = (text: string, seq: number) =>
      backend.publish({
        session: 4,
        seq,
        change: { type: 'agent', event: { type: 'assistant_text', text } }
      });

    said('unnumbered', 0);
    said('old', 2);

    expect(session.conversation.entries).toMatchObject([{ kind: 'text', text: 'unnumbered' }]);
  });

  it('takes back the running sessions it is asked to keep and stops the others', async () => {
    const { backend, registry } = setup();
    backend.running = [
      {
        id: 4,
        project: '/kept',
        workingDir: '/kept',
        resumed: null,
        owner: null,
        changes: [],
        seq: 0
      },
      {
        id: 5,
        project: '/gone',
        workingDir: '/gone',
        resumed: null,
        owner: null,
        changes: [],
        seq: 0
      }
    ];

    await registry.adoptRunning((known) => known.project === '/kept');

    expect([...registry.sessions.keys()]).toEqual([4]);
    expect(backend.orders).toEqual([{ session: 5, order: { type: 'stop' } }]);
  });

  it('lists the sessions that need the user', async () => {
    const { backend, registry } = setup();
    await registry.connect();
    await start(registry, '/a');
    const waiting = await start(registry, '/b');

    backend.publish({
      session: 2,
      change: { type: 'agent', event: { type: 'state_changed', state: 'waiting_for_user' } }
    });

    expect(registry.needingAttention).toEqual([waiting]);
  });

  it('forgets a session it was asked to forget', async () => {
    const { backend, registry } = setup();
    await registry.connect();
    const session = await start(registry, '/repo');

    registry.forget(session.id);
    backend.publish({ session: 1, change: { type: 'ended', errorOutput: [] } });

    expect(registry.sessions.size).toBe(0);
    expect(session.conversation.outcome).toBe('running');
  });

  it('stops listening when disconnected', async () => {
    const { backend, registry } = setup();
    const disconnect = await registry.connect();
    const session = await start(registry, '/repo');

    disconnect();
    backend.publish({ session: 1, change: { type: 'ended', errorOutput: [] } });

    expect(session.conversation.outcome).toBe('running');
  });

  it('draws random ids that fit a session id', () => {
    const id = randomSessionId();

    expect(Number.isInteger(id)).toBe(true);
    expect(id).toBeGreaterThanOrEqual(0);
    expect(id).toBeLessThan(2 ** 32);
  });
});
