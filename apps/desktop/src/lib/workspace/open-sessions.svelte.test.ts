import { describe, expect, it } from 'vitest';
import { FakeBackend } from '#lib/backend/fake-backend.js';
import { SessionRegistry } from '#lib/sessions/registry.svelte.js';
import { OpenSessions } from './open-sessions.svelte.js';

function setup() {
  let next = 0;
  const registry = new SessionRegistry(new FakeBackend(), () => ++next);
  return { registry, open: new OpenSessions(registry) };
}

describe('open sessions', () => {
  it('knows which project each open session belongs to', () => {
    const { registry, open } = setup();
    const session = registry.create('/shop/worktrees/1', null, '/shop');

    open.add('/shop', session.id);

    expect(open.of('/shop')).toEqual([session]);
    expect(open.projectOf(session.id)).toBe('/shop');
  });

  it('leaves out the sessions the registry no longer has', () => {
    const { registry, open } = setup();
    const session = registry.create('/shop');
    open.add('/shop', session.id);

    registry.forget(session.id);

    expect(open.of('/shop')).toEqual([]);
  });

  it('removes a session, or every session of a project', () => {
    const { registry, open } = setup();
    const first = registry.create('/shop');
    const second = registry.create('/shop');
    open.add('/shop', first.id);
    open.add('/shop', second.id);

    open.remove('/shop', first.id);
    expect(open.of('/shop')).toEqual([second]);
    open.forgetProject('/shop');

    expect(open.projectOf(second.id)).toBeUndefined();
  });
});
