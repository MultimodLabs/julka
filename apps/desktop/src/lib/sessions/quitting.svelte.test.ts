import { describe, expect, it } from 'vitest';
import { FakeBackend } from '#lib/backend/fake-backend.js';
import type { AppLifecycle } from '#lib/backend/backend.js';
import { SessionRegistry } from './registry.svelte.js';
import { Quitting } from './quitting.svelte.js';

class FakeLifecycle implements AppLifecycle {
  quits = 0;
  refusal: string | null = null;
  pending: Promise<void> | null = null;

  onQuitRequested(): Promise<() => void> {
    return Promise.resolve(() => undefined);
  }

  quit(): Promise<void> {
    this.quits += 1;
    if (this.refusal !== null) return Promise.reject(new Error(this.refusal));
    return this.pending ?? Promise.resolve();
  }
}

function setup() {
  const backend = new FakeBackend();
  let next = 0;
  const registry = new SessionRegistry(backend, () => ++next);
  const lifecycle = new FakeLifecycle();
  return { registry, lifecycle, quitting: new Quitting(registry, lifecycle) };
}

async function working(registry: SessionRegistry) {
  const session = registry.create('/repo');
  await registry.begin(session);
  session.apply({ type: 'agent', event: { type: 'state_changed', state: 'working' } });
  return session;
}

describe('quitting', () => {
  it('quits at once when no agent is at work', async () => {
    const { registry, lifecycle, quitting } = setup();
    const idle = registry.create('/repo');
    await registry.begin(idle);
    idle.apply({ type: 'agent', event: { type: 'state_changed', state: 'idle' } });

    await quitting.request();

    expect(lifecycle.quits).toBe(1);
    expect(quitting.asking).toBe(false);
  });

  it('asks first when agents are at work, then quits once confirmed', async () => {
    const { registry, lifecycle, quitting } = setup();
    await working(registry);
    await working(registry);

    await quitting.request();

    expect(quitting.asking).toBe(true);
    expect(quitting.working).toBe(2);
    expect(lifecycle.quits).toBe(0);
    await quitting.confirm();
    expect(lifecycle.quits).toBe(1);
    expect(quitting.asking).toBe(false);
  });

  it('keeps running when the user changes their mind', async () => {
    const { registry, lifecycle, quitting } = setup();
    await working(registry);
    await quitting.request();

    quitting.cancel();

    expect(quitting.asking).toBe(false);
    expect(lifecycle.quits).toBe(0);
  });

  it('ignores more quit requests while the agents are stopping', async () => {
    const { registry, lifecycle, quitting } = setup();
    await working(registry);
    lifecycle.pending = new Promise(() => undefined);
    await quitting.request();

    void quitting.confirm();
    await quitting.request();

    expect(quitting.stopping).toBe(true);
    expect(quitting.asking).toBe(false);
    expect(lifecycle.quits).toBe(1);
  });

  it('shows why Julka could not quit and lets the user try again', async () => {
    const { registry, lifecycle, quitting } = setup();
    await working(registry);
    lifecycle.refusal = 'quit is not allowed';
    await quitting.request();

    await quitting.confirm();

    expect(quitting.failure).toBe('quit is not allowed');
    expect(quitting.stopping).toBe(false);
    expect(quitting.asking).toBe(true);
  });
});
