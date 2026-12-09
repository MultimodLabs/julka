import { describe, expect, it } from 'vitest';
import { FakeBackend } from '#lib/backend/fake-backend.js';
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
    expect(workspace.sessionOf('/code/julka')).toBeNull();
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
    expect(workspace.sessionOf('/code/julka')).toBe(session);
  });

  it('resumes an earlier session of the selected project', async () => {
    const { backend, workspace } = setup();
    await workspace.addProject('/code/julka');

    await workspace.startClaude('s-old');

    expect(backend.started).toEqual([{ session: 1, workingDir: '/code/julka', resume: 's-old' }]);
  });

  it('lists the past sessions of the selected project', async () => {
    const { backend, workspace } = setup();
    await workspace.addProject('/code/julka');
    backend.pastSessions = [{ id: 's-old', title: 'Fix the build', updatedAt: null }];

    const sessions = await workspace.pastSessions();

    expect(sessions).toEqual(backend.pastSessions);
    expect(backend.listed).toEqual(['/code/julka']);
  });

  it('has no past sessions without a selected project', async () => {
    const { backend, workspace } = setup();

    expect(await workspace.pastSessions()).toEqual([]);
    expect(backend.listed).toEqual([]);
  });

  it('keeps one session per project', async () => {
    const { workspace } = setup();
    await workspace.addProject('/code/julka');
    const julka = await workspace.startClaude();
    await workspace.addProject('/code/sylius');
    const sylius = await workspace.startClaude();

    expect(workspace.sessionOf('/code/julka')).toBe(julka);
    expect(workspace.sessionOf('/code/sylius')).toBe(sylius);
  });

  it('starts Claude again in a project whose session has ended', async () => {
    const { backend, registry, workspace } = setup();
    await registry.connect();
    await workspace.addProject('/code/julka');
    const first = await workspace.startClaude();
    backend.publish({ session: first.id, change: { type: 'ended', errorOutput: [] } });

    const second = await workspace.startClaude();

    expect(workspace.sessionOf('/code/julka')).toBe(second);
    expect(registry.sessions.has(first.id)).toBe(false);
  });

  it('stops Claude when its project was removed while it was starting', async () => {
    const { backend, registry, workspace } = setup();
    await workspace.addProject('/code/julka');

    const starting = workspace.startClaude();
    await workspace.removeProject('/code/julka');

    await expect(starting).rejects.toThrow('The project was removed while Claude was starting');
    expect(backend.orders).toEqual([{ session: 1, order: { type: 'stop' } }]);
    expect(registry.sessions.size).toBe(0);
    expect(workspace.sessionOf('/code/julka')).toBeNull();
  });

  it('has no session for a project where Claude never started', async () => {
    const { workspace } = setup();
    await workspace.addProject('/code/julka');

    expect(workspace.sessionOf('/code/julka')).toBeNull();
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
