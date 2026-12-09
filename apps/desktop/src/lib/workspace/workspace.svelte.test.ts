import { describe, expect, it } from 'vitest';
import { FakeBackend } from '#lib/backend/fake-backend.js';
import type { PastSession } from '#lib/bindings.js';
import { FakeProjectStore } from '#lib/backend/fake-project-store.js';
import { SessionRegistry } from '#lib/sessions/registry.svelte.js';
import { Workspace } from './workspace.svelte.js';

function setup() {
  const backend = new FakeBackend();
  const store = new FakeProjectStore();
  let next = 0;
  const registry = new SessionRegistry(backend, () => ++next);
  const workspace = new Workspace(registry, store);
  return { backend, registry, store, workspace };
}

function settled(): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, 0));
}

describe('workspace', () => {
  it('loads the saved projects', async () => {
    const { store, workspace } = setup();
    store.saved = [{ path: '/code/julka', name: 'julka' }];

    await workspace.load();

    expect(workspace.projects).toEqual([{ path: '/code/julka', name: 'julka' }]);
  });

  it('saves an added project and selects it', async () => {
    const { store, workspace } = setup();

    await workspace.addProject('/code/julka');

    expect(store.saved).toEqual([{ path: '/code/julka', name: 'julka' }]);
    expect(workspace.projects).toEqual(store.saved);
    expect(workspace.current?.path).toBe('/code/julka');
  });

  it('lists a project only once', async () => {
    const { workspace } = setup();

    await workspace.addProject('/code/julka');
    await workspace.addProject('/code/julka');

    expect(workspace.projects).toHaveLength(1);
  });

  it('adds nothing when the project cannot be saved', async () => {
    const { store, workspace } = setup();
    store.failure = 'disk full';

    await expect(workspace.addProject('/code/julka')).rejects.toThrow('disk full');
    expect(workspace.projects).toEqual([]);
  });

  it('opens the project the user selects', async () => {
    const { workspace } = setup();
    await workspace.addProject('/code/julka');
    await workspace.addProject('/code/sylius');

    workspace.select('/code/julka');

    expect(workspace.current?.path).toBe('/code/julka');
  });

  it('removes a project from the list and the store', async () => {
    const { store, workspace } = setup();
    await workspace.addProject('/code/julka');
    await workspace.addProject('/code/sylius');

    await workspace.removeProject('/code/sylius');

    expect(workspace.projects.map((project) => project.path)).toEqual(['/code/julka']);
    expect(store.saved.map((project) => project.path)).toEqual(['/code/julka']);
    expect(workspace.current).toBeNull();
  });

  it('stops and forgets Claude in a project that is removed', async () => {
    const { backend, registry, workspace } = setup();
    await workspace.addProject('/code/julka');
    await workspace.startClaude();

    await workspace.removeProject('/code/julka');

    expect(backend.orders).toEqual([{ session: 1, order: { type: 'stop' } }]);
    expect(workspace.sessionsOf('/code/julka')).toEqual([]);
    expect(registry.sessions.size).toBe(0);
  });

  it('keeps a project whose Claude could not be stopped', async () => {
    const { backend, registry, store, workspace } = setup();
    await workspace.addProject('/code/julka');
    const session = await workspace.startClaude();
    backend.failure = 'no running session with id 1';

    await expect(workspace.removeProject('/code/julka')).rejects.toThrow(
      'no running session with id 1'
    );
    expect(workspace.projects.map((project) => project.path)).toEqual(['/code/julka']);
    expect(store.saved).toHaveLength(1);
    expect(registry.sessions.get(session.id)).toBe(session);
  });

  it('removes a project whose Claude has already ended', async () => {
    const { backend, registry, workspace } = setup();
    await registry.connect();
    await workspace.addProject('/code/julka');
    const session = await workspace.startClaude();
    backend.publish({ session: session.id, change: { type: 'ended', errorOutput: [] } });
    backend.failure = 'no running session with id 1';

    await workspace.removeProject('/code/julka');

    expect(workspace.projects).toEqual([]);
    expect(registry.sessions.size).toBe(0);
  });

  it('keeps following Claude when it cannot be stopped after its project was removed', async () => {
    const { backend, registry, workspace } = setup();
    await workspace.addProject('/code/julka');

    const starting = workspace.startClaude();
    backend.failure = 'busy';
    await workspace.removeProject('/code/julka');

    await expect(starting).rejects.toThrow('busy');
    expect(registry.sessions.size).toBe(1);
  });

  it('keeps the selection when another project is removed', async () => {
    const { workspace } = setup();
    await workspace.addProject('/code/sylius');
    await workspace.addProject('/code/julka');

    await workspace.removeProject('/code/sylius');

    expect(workspace.current?.path).toBe('/code/julka');
  });

  it('starts Claude in the selected project', async () => {
    const { backend, workspace } = setup();
    await workspace.addProject('/code/julka');

    const session = await workspace.startClaude();

    expect(backend.started).toEqual([{ session: 1, workingDir: '/code/julka', resume: null }]);
    expect(workspace.sessionsOf('/code/julka')).toEqual([session]);
    expect(workspace.currentSession).toBe(session);
  });

  it('resumes an earlier session of the selected project', async () => {
    const { backend, workspace } = setup();
    await workspace.addProject('/code/julka');

    await workspace.startClaude('s-old');

    expect(backend.started).toEqual([{ session: 1, workingDir: '/code/julka', resume: 's-old' }]);
  });

  it('stops Claude when its project was removed while it was starting', async () => {
    const { backend, registry, workspace } = setup();
    await workspace.addProject('/code/julka');

    const starting = workspace.startClaude();
    await workspace.removeProject('/code/julka');

    await expect(starting).rejects.toThrow('The project was removed while Claude was starting');
    expect(backend.orders).toEqual([{ session: 1, order: { type: 'stop' } }]);
    expect(registry.sessions.size).toBe(0);
    expect(workspace.sessionsOf('/code/julka')).toEqual([]);
  });

  it('has no session for a project where Claude never started', async () => {
    const { workspace } = setup();
    await workspace.addProject('/code/julka');

    expect(workspace.sessionsOf('/code/julka')).toEqual([]);
    expect(workspace.currentSession).toBeNull();
  });

  it('runs several sessions in a project at once', async () => {
    const { registry, workspace } = setup();
    await workspace.addProject('/code/julka');

    const first = await workspace.startClaude();
    const second = await workspace.startClaude();

    expect(workspace.sessionsOf('/code/julka')).toEqual([first, second]);
    expect(registry.sessions.size).toBe(2);
    expect(workspace.currentSession).toBe(second);
  });

  it('opens a session the user picks', async () => {
    const { workspace } = setup();
    await workspace.addProject('/code/julka');
    const first = await workspace.startClaude();
    await workspace.addProject('/code/sylius');
    await workspace.startClaude();

    workspace.openSession(first.id);

    expect(workspace.currentSession).toBe(first);
    expect(workspace.current?.path).toBe('/code/julka');
  });

  it('shows the last open session of a project when it is selected again', async () => {
    const { workspace } = setup();
    await workspace.addProject('/code/julka');
    const julka = await workspace.startClaude();
    await workspace.addProject('/code/sylius');

    workspace.select('/code/julka');

    expect(workspace.currentSession).toBe(julka);
  });

  it('shows the start of a project without open sessions', async () => {
    const { workspace } = setup();
    await workspace.addProject('/code/julka');
    await workspace.startClaude();
    await workspace.addProject('/code/sylius');

    expect(workspace.currentSession).toBeNull();
  });

  it('closes a session by stopping it and forgetting it', async () => {
    const { backend, registry, workspace } = setup();
    await workspace.addProject('/code/julka');
    const session = await workspace.startClaude();

    await workspace.closeSession(session.id);

    expect(backend.orders).toEqual([{ session: 1, order: { type: 'stop' } }]);
    expect(workspace.sessionsOf('/code/julka')).toEqual([]);
    expect(registry.sessions.size).toBe(0);
    expect(workspace.currentSession).toBeNull();
  });

  it('closes a session that has ended without stopping it', async () => {
    const { backend, registry, workspace } = setup();
    await registry.connect();
    await workspace.addProject('/code/julka');
    const session = await workspace.startClaude();
    backend.publish({ session: session.id, change: { type: 'ended', errorOutput: [] } });

    await workspace.closeSession(session.id);

    expect(backend.orders).toEqual([]);
    expect(workspace.sessionsOf('/code/julka')).toEqual([]);
  });

  it('loads the past sessions of a project when it is added', async () => {
    const { backend, workspace } = setup();
    backend.pastSessions = [{ id: 's-old', title: 'Fix the build', updatedAt: null }];

    await workspace.addProject('/code/julka');
    await settled();

    expect(workspace.pastSessionsOf('/code/julka')).toEqual(backend.pastSessions);
    expect(backend.listed).toEqual(['/code/julka']);
  });

  it('loads the past sessions again when a project is selected', async () => {
    const { backend, workspace } = setup();
    await workspace.addProject('/code/julka');
    await workspace.addProject('/code/sylius');

    workspace.select('/code/julka');
    await settled();

    expect(backend.listed).toEqual(['/code/julka', '/code/sylius', '/code/julka']);
  });

  it('has no past sessions before they are loaded', () => {
    const { workspace } = setup();

    expect(workspace.pastSessionsOf('/code/julka')).toBeNull();
  });

  it('keeps why the past sessions could not be loaded', async () => {
    const { backend, workspace } = setup();
    await workspace.addProject('/code/julka');
    backend.failure = 'npx not found';

    await workspace.refreshPast('/code/julka');

    expect(workspace.pastFailureOf('/code/julka')).toBe('npx not found');
  });

  it('leaves out the past sessions already open', async () => {
    const { backend, workspace } = setup();
    await workspace.addProject('/code/julka');
    await settled();
    backend.pastSessions = [
      { id: 's-old', title: 'Fix the build', updatedAt: null },
      { id: 's-older', title: 'Add tests', updatedAt: null }
    ];
    await workspace.refreshPast('/code/julka');

    await workspace.startClaude('s-old');

    expect(workspace.pastSessionsOf('/code/julka')).toEqual([backend.pastSessions[1]]);
  });

  it('opens a past session already open instead of resuming it twice', async () => {
    const { backend, workspace } = setup();
    await workspace.addProject('/code/julka');
    const resumed = await workspace.startClaude('s-old');
    await workspace.startClaude();

    const again = await workspace.startClaude('s-old');

    expect(again).toBe(resumed);
    expect(workspace.currentSession).toBe(resumed);
    expect(backend.started).toHaveLength(2);
  });

  it('resumes a past session only once when it is asked twice at once', async () => {
    const { backend, workspace } = setup();
    await workspace.addProject('/code/julka');

    const [first, second] = await Promise.all([
      workspace.startClaude('s-old'),
      workspace.startClaude('s-old')
    ]);

    expect(first).toBe(second);
    expect(backend.started).toHaveLength(1);
  });

  it('starts an ended session again where it stopped', async () => {
    const { backend, registry, workspace } = setup();
    await registry.connect();
    await workspace.addProject('/code/julka');
    const ended = await workspace.startClaude();
    ended.draft = 'Fix the checkout';
    await ended.send();
    backend.publish({
      session: ended.id,
      change: {
        type: 'agent',
        event: { type: 'session_started', sessionId: 's-1', model: '', models: [] }
      }
    });
    backend.publish({ session: ended.id, change: { type: 'ended', errorOutput: [] } });

    const again = await workspace.restart(ended.id);

    expect(backend.started.at(-1)).toEqual({
      session: 2,
      workingDir: '/code/julka',
      resume: 's-1'
    });
    expect(again.title).toBe('Fix the checkout');
    expect(workspace.sessionsOf('/code/julka')).toEqual([again]);
    expect(registry.sessions.has(ended.id)).toBe(false);
    expect(workspace.currentSession).toBe(again);
  });

  it('stays on the project the user went to while a session was starting', async () => {
    const { workspace } = setup();
    await workspace.addProject('/code/sylius');
    await workspace.addProject('/code/julka');

    const starting = workspace.startClaude();
    workspace.select('/code/sylius');
    const session = await starting;

    expect(workspace.current?.path).toBe('/code/sylius');
    expect(workspace.sessionsOf('/code/julka')).toEqual([session]);
  });

  it('comes back to the session the user was looking at', async () => {
    const { workspace } = setup();
    await workspace.addProject('/code/julka');
    const first = await workspace.startClaude();
    await workspace.startClaude();
    workspace.openSession(first.id);
    await workspace.addProject('/code/sylius');

    workspace.select('/code/julka');

    expect(workspace.currentSession).toBe(first);
  });

  it('keeps the session in view when its project is selected again', async () => {
    const { workspace } = setup();
    await workspace.addProject('/code/julka');
    const first = await workspace.startClaude();
    await workspace.startClaude();
    workspace.openSession(first.id);

    workspace.select('/code/julka');

    expect(workspace.currentSession).toBe(first);
  });

  it('forgets the sessions it could stop when a project cannot be removed', async () => {
    const { backend, registry, workspace } = setup();
    await workspace.addProject('/code/julka');
    const stopped = await workspace.startClaude();
    const stuck = await workspace.startClaude();
    backend.failingOrders = [stuck.id];

    await expect(workspace.removeProject('/code/julka')).rejects.toThrow();

    expect(registry.sessions.has(stopped.id)).toBe(false);
    expect(workspace.sessionsOf('/code/julka')).toEqual([stuck]);
    expect(workspace.projects.map((project) => project.path)).toEqual(['/code/julka']);
  });

  it('does not open a session closed while it was starting', async () => {
    const { workspace } = setup();
    await workspace.addProject('/code/julka');

    const starting = workspace.startClaude();
    await workspace.closeSession(1);

    await expect(starting).rejects.toThrow('The session was closed while Claude was starting');
    expect(workspace.sessionsOf('/code/julka')).toEqual([]);
    expect(workspace.currentSession).toBeNull();
  });

  it('shows another open session when the one in view was stopped by a failed removal', async () => {
    const { backend, workspace } = setup();
    await workspace.addProject('/code/julka');
    const stuck = await workspace.startClaude();
    const stopped = await workspace.startClaude();
    backend.failingOrders = [stuck.id];
    workspace.openSession(stopped.id);

    await expect(workspace.removeProject('/code/julka')).rejects.toThrow();

    expect(workspace.currentSession).toBe(stuck);
  });

  it('keeps the newest list of past sessions when answers arrive out of order', async () => {
    const { backend, workspace } = setup();
    await workspace.addProject('/code/julka');
    await settled();
    const answers: ((sessions: PastSession[]) => void)[] = [];
    backend.listSessions = () => new Promise((resolve) => answers.push(resolve));

    const older = workspace.refreshPast('/code/julka');
    const newer = workspace.refreshPast('/code/julka');
    answers[1]([{ id: 's-new', title: null, updatedAt: null }]);
    answers[0]([{ id: 's-stale', title: null, updatedAt: null }]);
    await Promise.all([older, newer]);

    expect(workspace.pastSessionsOf('/code/julka')).toEqual([
      { id: 's-new', title: null, updatedAt: null }
    ]);
  });

  it('drops past sessions that arrive for a project already removed', async () => {
    const { backend, workspace } = setup();
    await workspace.addProject('/code/julka');
    await settled();
    let answer: (sessions: PastSession[]) => void = () => {};
    backend.listSessions = () => new Promise((resolve) => (answer = resolve));

    const loading = workspace.refreshPast('/code/julka');
    await workspace.removeProject('/code/julka');
    answer([{ id: 's-old', title: null, updatedAt: null }]);
    await loading;

    expect(workspace.pastSessionsOf('/code/julka')).toBeNull();
  });

  it('cannot start Claude without a selected project', async () => {
    const { workspace } = setup();

    await expect(workspace.startClaude()).rejects.toThrow('No project is selected');
  });

  it('shows project paths from the home folder once it is known', () => {
    const { workspace } = setup();

    expect(workspace.displayPath('/Users/me/code/julka')).toBe('/Users/me/code/julka');
    workspace.home = '/Users/me';
    expect(workspace.displayPath('/Users/me/code/julka')).toBe('~/code/julka');
  });
});
