import { describe, expect, it } from 'vitest';
import { FakeBackend } from '#lib/backend/fake-backend.js';
import { SessionRegistry } from '#lib/sessions/registry.svelte.js';
import { PastSessions } from './past-sessions.svelte.js';

function setup(projects = ['/shop']) {
  const backend = new FakeBackend();
  const history = new PastSessions(new SessionRegistry(backend), (path) => projects.includes(path));
  return { backend, history };
}

const past = (id: string) => ({ id, cwd: '/shop', title: null, updatedAt: null });

describe('past sessions', () => {
  it('keeps the sessions it already showed in their place and puts new ones first', async () => {
    const { backend, history } = setup();
    backend.pastSessions = [past('a'), past('b')];
    await history.refresh('/shop');

    backend.pastSessions = [past('b'), past('c'), past('a')];
    await history.refresh('/shop');

    expect(history.of('/shop')?.map((session) => session.id)).toEqual(['c', 'a', 'b']);
  });

  it('drops the answer for a folder that is no longer a project', async () => {
    const { backend, history } = setup([]);
    backend.pastSessions = [past('a')];

    await history.refresh('/shop');

    expect(history.hasLoaded('/shop')).toBe(false);
  });

  it('remembers why the list failed until it loads again', async () => {
    const { backend, history } = setup();
    backend.failure = 'claude not found';
    await history.refresh('/shop');
    expect(history.failureOf('/shop')).toBe('claude not found');

    backend.failure = null;
    await history.refresh('/shop');

    expect(history.failureOf('/shop')).toBeNull();
  });

  it('forgets everything about a project', async () => {
    const { backend, history } = setup();
    backend.pastSessions = [past('a')];
    await history.refresh('/shop');

    history.forget('/shop');

    expect(history.of('/shop')).toBeNull();
    expect(history.wasAsked('/shop')).toBe(false);
    expect(history.worktreesOf('/shop')).toEqual([]);
  });
});
