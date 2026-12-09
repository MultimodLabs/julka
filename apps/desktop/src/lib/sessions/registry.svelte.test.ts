import { describe, expect, it } from 'vitest';
import { FakeBackend } from '#lib/backend/fake-backend.js';
import { randomSessionId, SessionRegistry } from './registry.svelte.js';

function setup() {
  const backend = new FakeBackend();
  let next = 0;
  const registry = new SessionRegistry(backend, () => ++next);
  return { backend, registry };
}

describe('session registry', () => {
  it('resumes an earlier session of a folder', async () => {
    const { backend, registry } = setup();

    await registry.start('/repo', {
      id: 's-old',
      cwd: '/repo',
      title: 'Fix the build',
      updatedAt: null
    });

    expect(backend.started).toEqual([{ session: 1, workingDir: '/repo', resume: 's-old' }]);
  });

  it('starts a session in a folder under a new id', async () => {
    const { backend, registry } = setup();

    const session = await registry.start('/repo');

    expect(backend.started).toEqual([{ session: 1, workingDir: '/repo', resume: null }]);
    expect(registry.sessions.get(1)).toBe(session);
  });

  it('routes each update to its own session', async () => {
    const { backend, registry } = setup();
    await registry.connect();
    const first = await registry.start('/a');
    const second = await registry.start('/b');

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

    const starting = registry.start('/repo');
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
    const running = await registry.start('/a');

    await expect(registry.start('/b')).rejects.toThrow('session 1 is already running');
    expect(registry.sessions.get(1)).toBe(running);
    expect(backend.started).toHaveLength(1);
  });

  it('forgets a session that could not start', async () => {
    const { backend, registry } = setup();
    backend.failure = 'claude not found';

    await expect(registry.start('/repo')).rejects.toThrow('claude not found');
    expect(registry.sessions.size).toBe(0);
  });

  it('lists the sessions that need the user', async () => {
    const { backend, registry } = setup();
    await registry.connect();
    await registry.start('/a');
    const waiting = await registry.start('/b');

    backend.publish({
      session: 2,
      change: { type: 'agent', event: { type: 'state_changed', state: 'waiting_for_user' } }
    });

    expect(registry.needingAttention).toEqual([waiting]);
  });

  it('forgets a session it was asked to forget', async () => {
    const { backend, registry } = setup();
    await registry.connect();
    const session = await registry.start('/repo');

    registry.forget(session.id);
    backend.publish({ session: 1, change: { type: 'ended', errorOutput: [] } });

    expect(registry.sessions.size).toBe(0);
    expect(session.conversation.outcome).toBe('running');
  });

  it('stops listening when disconnected', async () => {
    const { backend, registry } = setup();
    const disconnect = await registry.connect();
    const session = await registry.start('/repo');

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
