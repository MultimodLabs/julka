import { describe, expect, it } from 'vitest';
import { FakeBackend } from '#lib/backend/fake-backend.js';
import type { ProjectHistory } from '#lib/bindings.js';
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

  it('puts the sessions still running back in their project when it loads', async () => {
    const { backend, store, workspace } = setup();
    store.saved = [{ path: '/code/julka', name: 'julka' }];
    backend.running = [
      {
        id: 4,
        project: '/code/julka',
        workingDir: '/code/julka',
        resumed: null,
        owner: null,
        changes: [],
        seq: 0
      }
    ];

    await workspace.load();

    expect(workspace.sessionsOf('/code/julka').map((session) => session.id)).toEqual([4]);
    expect(workspace.currentSession).toBeNull();
  });

  it('takes back the running sessions even when the projects cannot be read', async () => {
    const { backend, store, workspace } = setup();
    store.failure = 'disk full';
    backend.running = [
      {
        id: 4,
        project: '/code/julka',
        workingDir: '/code/julka',
        resumed: null,
        owner: null,
        changes: [],
        seq: 0
      }
    ];

    await expect(workspace.load()).rejects.toThrow('disk full');

    expect(backend.orders).toEqual([{ session: 4, order: { type: 'stop' } }]);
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

  it('folds the project in view when it is clicked again', async () => {
    const { workspace } = setup();
    await workspace.addProject('/code/julka');

    workspace.clickProject('/code/julka');
    expect(workspace.isFolded('/code/julka')).toBe(true);
    workspace.clickProject('/code/julka');
    expect(workspace.isFolded('/code/julka')).toBe(false);
  });

  it('opens and unfolds a project that is not in view', async () => {
    const { workspace } = setup();
    await workspace.addProject('/code/julka');
    await workspace.addProject('/code/sylius');
    workspace.toggleProject('/code/julka');

    workspace.clickProject('/code/julka');

    expect(workspace.current?.path).toBe('/code/julka');
    expect(workspace.isFolded('/code/julka')).toBe(false);
  });

  it('goes back to the project from one of its sessions without folding it', async () => {
    const { workspace } = setup();
    await workspace.addProject('/code/julka');
    await workspace.startClaude();

    workspace.clickProject('/code/julka');

    expect(workspace.currentSession).toBeNull();
    expect(workspace.isFolded('/code/julka')).toBe(false);
  });

  it('unfolds a project once it is selected', async () => {
    const { workspace } = setup();
    await workspace.addProject('/code/julka');
    await workspace.addProject('/code/sylius');
    workspace.toggleProject('/code/julka');

    workspace.select('/code/julka');

    expect(workspace.isFolded('/code/julka')).toBe(false);
  });

  it('folds any project without opening it', async () => {
    const { workspace } = setup();
    await workspace.addProject('/code/julka');
    await workspace.addProject('/code/sylius');

    workspace.toggleProject('/code/julka');

    expect(workspace.current?.path).toBe('/code/sylius');
    expect(workspace.isFolded('/code/julka')).toBe(true);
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

  it('shows nothing once the project of the past session in view is removed', async () => {
    const { workspace } = await withPast('Fix the build');
    void workspace.openPast('/code/julka', 's-1');

    await workspace.removeProject('/code/julka');

    expect(workspace.currentPast).toBeNull();
    expect(workspace.current).toBeNull();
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

  it('shows the start of a project when the project itself is selected', async () => {
    const { workspace } = setup();
    await workspace.addProject('/code/julka');
    await workspace.startClaude();
    await workspace.addProject('/code/sylius');

    workspace.select('/code/julka');

    expect(workspace.current?.path).toBe('/code/julka');
    expect(workspace.currentSession).toBeNull();
    expect(workspace.currentPast).toBeNull();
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
    backend.pastSessions = [
      { id: 's-old', cwd: '/code/julka', title: 'Fix the build', updatedAt: null }
    ];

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

  it('keeps a resumed past session where it was listed', async () => {
    const { workspace } = await withPast('Fix the build', 'Add tests', 'Bump deps');

    await workspace.openPast('/code/julka', 's-2');

    expect(rowsOf(workspace)).toEqual(['past s-1', 'open Add tests', 'past s-3']);
  });

  it('lists new sessions above past ones, newest first', async () => {
    const { workspace } = await withPast('Fix the build');
    const first = await workspace.startClaude();
    first.draft = 'First';
    await workspace.startClaude();

    expect(rowsOf(workspace)).toEqual(['open New session', 'open New session', 'past s-1']);
    expect(workspace.rowsOf('/code/julka')[1]).toEqual({ kind: 'open', session: first });
  });

  it('lists a resumed session once even when the agent renamed it', async () => {
    const { workspace } = await withPast('Fix the build', 'Add tests');
    await workspace.openPast('/code/julka', 's-1');
    const resumed = workspace.currentSession;
    if (resumed === null) throw new Error('the session should be open');
    resumed.apply({
      type: 'agent',
      event: { type: 'session_started', sessionId: 's-2', model: 'opus', models: [] }
    });

    expect(rowsOf(workspace)).toEqual(['open Fix the build']);
  });

  it('keeps the order of past sessions when the agent dates them again', async () => {
    const { backend, workspace } = await withPast('Fix the build', 'Add tests', 'Bump deps');
    backend.pastSessions = [
      { id: 's-3', cwd: '/code/julka', title: 'Bump deps', updatedAt: '2026-12-10T12:00:00Z' },
      { id: 's-1', cwd: '/code/julka', title: 'Fix the build', updatedAt: null },
      { id: 's-2', cwd: '/code/julka', title: 'Add tests', updatedAt: null }
    ];

    await workspace.refreshPast('/code/julka');

    expect(rowsOf(workspace)).toEqual(['past s-1', 'past s-2', 'past s-3']);
    expect(workspace.pastSessionsOf('/code/julka')?.[2].updatedAt).toBe('2026-12-10T12:00:00Z');
  });

  it('adds past sessions it did not know above the others and drops the ones gone', async () => {
    const { backend, workspace } = await withPast('Fix the build', 'Add tests');
    backend.pastSessions = [
      { id: 's-new', cwd: '/code/julka', title: 'Write docs', updatedAt: null },
      { id: 's-2', cwd: '/code/julka', title: 'Add tests', updatedAt: null }
    ];

    await workspace.refreshPast('/code/julka');

    expect(rowsOf(workspace)).toEqual(['past s-new', 'past s-2']);
  });

  it('groups the sessions of each worktree under it, the project folder first', async () => {
    const { backend, workspace } = setup();
    const worktree = { path: '/code/julka/worktrees/56064', branch: 'fix/checkout', main: false };
    backend.worktrees = [{ path: '/code/julka', branch: 'release', main: true }, worktree];
    backend.pastSessions = [
      { id: 's-wt', cwd: worktree.path, title: 'Fix checkout', updatedAt: null },
      { id: 's-main', cwd: '/code/julka/', title: 'Bump deps', updatedAt: null }
    ];
    await workspace.addProject('/code/julka');
    await settled();
    await workspace.openPast('/code/julka', 's-wt');

    const groups = workspace.groupsOf('/code/julka');

    expect(groups.map(({ folder, name, head }) => ({ folder, name, head }))).toEqual([
      { folder: null, name: 'julka', head: 'release' },
      { folder: worktree.path, name: '56064', head: 'fix/checkout' }
    ]);
    expect(groups.map((group) => group.rows.map((row) => row.kind))).toEqual([['past'], ['open']]);
  });

  it('names each worktree after the ticket it works on, sessions or not', async () => {
    const { backend, workspace } = setup();
    const worktree = { path: '/code/julka/worktrees/fix-431', branch: 'fix/#431', main: false };
    backend.worktrees = [{ path: '/code/julka', branch: 'release', main: true }, worktree];
    backend.tickets.set(worktree.path, { number: 431, title: 'Lower the entry barrier' });
    await workspace.addProject('/code/julka');
    await settled();

    expect(workspace.groupsOf('/code/julka').map((group) => group.ticket)).toEqual([
      null,
      { number: 431, title: 'Lower the entry barrier' }
    ]);
  });

  it('keeps every session in the project group when it has no worktree sessions', async () => {
    const { workspace } = await withPast('Fix the build', 'Add tests');

    const groups = workspace.groupsOf('/code/julka');

    expect(groups).toHaveLength(1);
    expect(groups[0].rows).toEqual(workspace.rowsOf('/code/julka'));
  });

  it('puts the sessions of a project that is itself a worktree first', async () => {
    const { backend, workspace } = setup();
    backend.worktrees = [
      { path: '/code/julka', branch: 'release', main: true },
      { path: '/code/julka-wt', branch: 'feature', main: false }
    ];
    backend.pastSessions = [
      { id: 's-main', cwd: '/code/julka', title: null, updatedAt: null },
      { id: 's-here', cwd: '/code/julka-wt', title: null, updatedAt: null }
    ];
    await workspace.addProject('/code/julka-wt');
    await settled();

    const groups = workspace.groupsOf('/code/julka-wt');

    expect(groups.map(({ folder, head }) => ({ folder, head }))).toEqual([
      { folder: null, head: 'feature' },
      { folder: '/code/julka', head: 'release' }
    ]);
    expect(groups[0].rows).toEqual([{ kind: 'past', past: backend.pastSessions[1] }]);
  });

  it('shows a detached worktree as detached and an unknown one without a head', async () => {
    const { backend, workspace } = setup();
    backend.worktrees = [{ path: '/code/julka/worktrees/review', branch: null, main: false }];
    backend.pastSessions = [
      { id: 's-review', cwd: '/code/julka/worktrees/review', title: null, updatedAt: null },
      { id: 's-gone', cwd: '/code/julka/worktrees/old', title: null, updatedAt: null }
    ];
    await workspace.addProject('/code/julka');
    await settled();

    expect(workspace.groupsOf('/code/julka').map(({ name, head }) => ({ name, head }))).toEqual([
      { name: 'julka', head: null },
      { name: 'review', head: 'detached' },
      { name: 'old', head: null }
    ]);
  });

  it('shows only the open sessions of a project that is not selected', async () => {
    const { workspace } = await withPast('Fix the build');
    const session = await workspace.startClaude();
    await workspace.addProject('/code/sylius');

    expect(workspace.groupsOf('/code/julka')[0].rows).toEqual([{ kind: 'open', session }]);
  });

  it('shows the past sessions of every project while searching', async () => {
    const { workspace } = await withPast('Fix the build');
    await workspace.addProject('/code/sylius');

    expect(workspace.groupsOf('/code/julka', true)[0].rows.map((row) => row.kind)).toEqual([
      'past'
    ]);
  });

  it('loads once the past sessions of the projects never opened when a search starts', async () => {
    const { backend, store, workspace } = setup();
    store.saved = [
      { path: '/code/julka', name: 'julka' },
      { path: '/code/sylius', name: 'sylius' }
    ];
    await workspace.load();
    workspace.select('/code/julka');
    await settled();
    backend.listed = [];

    await workspace.loadPastForSearch();
    await workspace.loadPastForSearch();

    expect(backend.listed).toEqual(['/code/sylius']);
  });

  it('hides the past sessions when they could not be loaded again', async () => {
    const { backend, workspace } = await withPast('Fix the build');
    backend.listSessions = () => Promise.reject(new Error('npx not found'));

    await workspace.refreshPast('/code/julka');

    expect(workspace.groupsOf('/code/julka')[0].rows).toEqual([]);
  });

  it('lists only open sessions until the past ones are loaded', async () => {
    const { workspace } = setup();
    await workspace.addProject('/code/julka');
    const session = await workspace.startClaude();

    expect(workspace.rowsOf('/code/julka')).toEqual([{ kind: 'open', session }]);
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

  it('refuses to close a session while Claude is starting it', async () => {
    const { backend, workspace } = setup();
    await workspace.addProject('/code/julka');

    const starting = workspace.startClaude();

    await expect(workspace.closeSession(1)).rejects.toThrow(
      'Claude is still starting this session'
    );
    expect(await starting).toBe(workspace.currentSession);
    expect(backend.orders).toEqual([]);
  });

  it('shows the start of the project when the session in view was stopped by a failed removal', async () => {
    const { backend, workspace } = setup();
    await workspace.addProject('/code/julka');
    const stuck = await workspace.startClaude();
    const stopped = await workspace.startClaude();
    backend.failingOrders = [stuck.id];
    workspace.openSession(stopped.id);

    await expect(workspace.removeProject('/code/julka')).rejects.toThrow();

    expect(workspace.currentSession).toBeNull();
    expect(workspace.current?.path).toBe('/code/julka');
  });

  it('keeps the newest list of past sessions when answers arrive out of order', async () => {
    const { backend, workspace } = setup();
    await workspace.addProject('/code/julka');
    await settled();
    const answers: ((history: ProjectHistory) => void)[] = [];
    backend.listSessions = () => new Promise((resolve) => answers.push(resolve));

    const older = workspace.refreshPast('/code/julka');
    const newer = workspace.refreshPast('/code/julka');
    answers[1]({
      worktrees: [],
      sessions: [{ id: 's-new', cwd: '/code/julka', title: null, updatedAt: null }]
    });
    answers[0]({
      worktrees: [],
      sessions: [{ id: 's-stale', cwd: '/code/julka', title: null, updatedAt: null }]
    });
    await Promise.all([older, newer]);

    expect(workspace.pastSessionsOf('/code/julka')).toEqual([
      { id: 's-new', cwd: '/code/julka', title: null, updatedAt: null }
    ]);
  });

  it('drops past sessions that arrive for a project already removed', async () => {
    const { backend, workspace } = setup();
    await workspace.addProject('/code/julka');
    await settled();
    let answer: (history: ProjectHistory) => void = () => {};
    backend.listSessions = () => new Promise((resolve) => (answer = resolve));

    const loading = workspace.refreshPast('/code/julka');
    await workspace.removeProject('/code/julka');
    answer({
      worktrees: [],
      sessions: [{ id: 's-old', cwd: '/code/julka', title: null, updatedAt: null }]
    });
    await loading;

    expect(workspace.pastSessionsOf('/code/julka')).toBeNull();
  });

  it('loads the past sessions of a project whose session is opened from the sidebar', async () => {
    const { backend, workspace } = setup();
    await workspace.addProject('/code/julka');
    const julka = await workspace.startClaude();
    await workspace.addProject('/code/sylius');
    await settled();
    backend.listed = [];

    workspace.openSession(julka.id);
    await settled();

    expect(backend.listed).toEqual(['/code/julka']);
  });

  function rowsOf(workspace: Workspace): string[] {
    return workspace
      .rowsOf('/code/julka')
      .map((row) =>
        row.kind === 'open'
          ? `open ${row.session.title}`
          : row.kind === 'past'
            ? `past ${row.past.id}`
            : 'starting'
      );
  }

  async function withPast(...titles: string[]) {
    const fixture = setup();
    fixture.backend.pastSessions = titles.map((title, index) => ({
      id: `s-${index + 1}`,
      cwd: '/code/julka',
      title,
      updatedAt: null
    }));
    await fixture.workspace.addProject('/code/julka');
    await settled();
    return fixture;
  }

  it('opens a past session by resuming it straight away', async () => {
    const { backend, workspace } = await withPast('Fix the build');

    await workspace.openPast('/code/julka', 's-1');

    expect(backend.started).toEqual([{ session: 1, workingDir: '/code/julka', resume: 's-1' }]);
    expect(workspace.currentSession?.title).toBe('Fix the build');
  });

  it('resumes a past session in the worktree it ran in', async () => {
    const { backend, workspace } = setup();
    backend.pastSessions = [
      { id: 's-wt', cwd: '/code/julka/worktrees/56064', title: 'Fix checkout', updatedAt: null }
    ];
    await workspace.addProject('/code/julka');
    await settled();

    await workspace.openPast('/code/julka', 's-wt');

    expect(backend.started).toEqual([
      { session: 1, workingDir: '/code/julka/worktrees/56064', resume: 's-wt' }
    ]);
    expect(workspace.sessionsOf('/code/julka')).toHaveLength(1);
  });

  it('starts a new session in a worktree of the project', async () => {
    const { backend, workspace } = setup();
    const worktree = { path: '/code/julka/worktrees/56064', branch: 'fix/checkout', main: false };
    backend.worktrees = [worktree];
    await workspace.addProject('/code/julka');
    await settled();

    const session = await workspace.startClaudeIn('/code/julka', worktree.path);

    expect(backend.started).toEqual([{ session: 1, workingDir: worktree.path, resume: null }]);
    expect(workspace.currentSession).toBe(session);
    expect(workspace.groupsOf('/code/julka').map((group) => group.folder)).toEqual([
      null,
      worktree.path
    ]);
  });

  it('shows a starting row in the worktree while Claude starts there', async () => {
    const { backend, workspace } = setup();
    const worktree = { path: '/code/julka/worktrees/56064', branch: 'fix/checkout', main: false };
    backend.worktrees = [worktree];
    await workspace.addProject('/code/julka');
    await settled();

    const starting = workspace.startClaudeIn('/code/julka', worktree.path);

    const groups = workspace.groupsOf('/code/julka');
    expect(groups.map((group) => group.folder)).toEqual([null, worktree.path]);
    expect(groups[1].rows.map((row) => row.kind)).toEqual(['starting']);
    expect(workspace.startingInView).toBe(true);
    await starting;
    expect(workspace.groupsOf('/code/julka')[1].rows.map((row) => row.kind)).toEqual(['open']);
    expect(workspace.startingInView).toBe(false);
  });

  it('shows a starting row above the sessions of the project while Claude starts', async () => {
    const { workspace } = await withPast('Fix the build');

    const starting = workspace.startClaude();

    expect(rowsOf(workspace)).toEqual(['starting', 'past s-1']);
    await starting;
    expect(rowsOf(workspace)).toEqual(['open New session', 'past s-1']);
  });

  it('drops the starting row when Claude fails to start', async () => {
    const { backend, workspace } = setup();
    await workspace.addProject('/code/julka');
    backend.failure = 'claude not found';

    await expect(workspace.startClaude()).rejects.toThrow('claude not found');

    expect(workspace.rowsOf('/code/julka')).toEqual([]);
    expect(workspace.startingInView).toBe(false);
  });

  it('is no longer starting in view once the user went elsewhere', async () => {
    const { workspace } = setup();
    await workspace.addProject('/code/julka');
    await workspace.addProject('/code/shop');
    workspace.select('/code/julka');

    const starting = workspace.startClaude();
    workspace.select('/code/shop');

    expect(workspace.startingInView).toBe(false);
    expect(workspace.rowsOf('/code/julka').map((row) => row.kind)).toEqual(['starting']);
    await starting;
  });

  it('locates the project in view on its branch', async () => {
    const { backend, workspace } = setup();
    backend.worktrees = [{ path: '/code/julka', branch: 'release', main: true }];
    await workspace.addProject('/code/julka');
    await settled();

    expect(workspace.location).toEqual({
      project: 'julka',
      worktree: null,
      branch: 'release',
      path: '/code/julka'
    });
  });

  it('locates a session in view inside its worktree', async () => {
    const { backend, workspace } = setup();
    const worktree = { path: '/code/julka/worktrees/56064', branch: 'fix/checkout', main: false };
    backend.worktrees = [{ path: '/code/julka', branch: 'release', main: true }, worktree];
    await workspace.addProject('/code/julka');
    await settled();

    await workspace.startClaudeIn('/code/julka', worktree.path);

    expect(workspace.location).toEqual({
      project: 'julka',
      worktree: '56064',
      branch: 'fix/checkout',
      path: '/code/julka/worktrees/56064'
    });
  });

  it('locates a session in a folder that is not a worktree in its project', async () => {
    const { backend, workspace } = setup();
    backend.pastSessions = [
      { id: 's-api', cwd: '/code/julka/packages/api', title: null, updatedAt: null }
    ];
    await workspace.addProject('/code/julka');
    await settled();

    await workspace.openPast('/code/julka', 's-api');

    expect(workspace.location).toEqual({
      project: 'julka',
      worktree: null,
      branch: null,
      path: '/code/julka/packages/api'
    });
  });

  it('locates nothing when no project is in view', () => {
    expect(setup().workspace.location).toBeNull();
  });

  it('starts a session in a worktree it just created and lists that worktree', async () => {
    const { backend, workspace } = setup();
    await workspace.addProject('/code/julka');
    await settled();
    const created = { path: '/code/worktrees/julka/fix-1-x', branch: 'fix/#1-x', main: false };
    backend.worktrees = [created];

    await workspace.startClaudeInNew('/code/julka', created);

    expect(backend.started.map((start) => start.workingDir)).toEqual([
      '/code/worktrees/julka/fix-1-x'
    ]);
    expect(workspace.groupsOf('/code/julka').map((group) => group.folder)).toContain(created.path);
  });

  it('returns to the open session of a worktree instead of starting another', async () => {
    const { backend, workspace } = setup();
    await workspace.addProject('/code/julka');
    await settled();
    const created = { path: '/code/worktrees/julka/fix-1-x', branch: 'fix/#1-x', main: false };
    backend.worktrees = [created];
    const first = await workspace.startClaudeInNew('/code/julka', created);
    workspace.select('/code/julka');

    const shown = await workspace.openOrStartIn('/code/julka', created);

    expect([shown, workspace.currentSession, backend.started.length]).toEqual([null, first, 1]);
  });

  it('starts another session in a worktree whose session has ended', async () => {
    const { backend, registry, workspace } = setup();
    await registry.connect();
    await workspace.addProject('/code/julka');
    await settled();
    const created = { path: '/code/worktrees/julka/fix-1-x', branch: 'fix/#1-x', main: false };
    backend.worktrees = [created];
    const first = await workspace.startClaudeInNew('/code/julka', created);
    backend.publish({ session: first.id, change: { type: 'ended', errorOutput: [] } });
    await settled();

    await workspace.openOrStartIn('/code/julka', created);

    expect(backend.started.length).toBe(2);
  });

  it('resumes the latest past session of a worktree where none is open', async () => {
    const { backend, workspace } = setup();
    const created = { path: '/code/worktrees/julka/fix-1-x', branch: 'fix/#1-x', main: false };
    backend.worktrees = [created];
    backend.pastSessions = [
      { id: 's-2', cwd: created.path, title: 'Ticket #1', updatedAt: null },
      { id: 's-1', cwd: created.path, title: 'Older', updatedAt: null }
    ];
    await workspace.addProject('/code/julka');
    await settled();

    const shown = await workspace.openOrStartIn('/code/julka', created);

    expect([shown, backend.started]).toEqual([
      null,
      [{ session: 1, workingDir: created.path, resume: 's-2' }]
    ]);
  });

  it('opens the latest session of a worktree picked by its folder', async () => {
    const { backend, workspace } = setup();
    const created = { path: '/code/worktrees/julka/fix-1-x', branch: 'fix/#1-x', main: false };
    backend.worktrees = [created];
    backend.pastSessions = [{ id: 's-1', cwd: created.path, title: 'Ticket #1', updatedAt: null }];
    await workspace.addProject('/code/julka');
    await settled();

    await workspace.openWorktree('/code/julka', created.path);

    expect(backend.started).toEqual([{ session: 1, workingDir: created.path, resume: 's-1' }]);
  });

  it('opens nothing in a folder that is no longer a worktree', async () => {
    const { backend, workspace } = setup();
    await workspace.addProject('/code/julka');
    await settled();

    await expect(
      workspace.openWorktree('/code/julka', '/code/worktrees/julka/gone')
    ).rejects.toThrow('This worktree no longer exists');
    expect(backend.started).toEqual([]);
  });

  it('removes a worktree after stopping the agents working in it', async () => {
    const { backend, store, workspace } = setup();
    await workspace.addProject('/code/julka');
    await settled();
    const created = { path: '/code/worktrees/julka/fix-1-x', branch: 'fix/#1-x', main: false };
    backend.worktrees = [created];
    await workspace.startClaudeInNew('/code/julka', created);

    await workspace.removeWorktree('/code/julka', created.path);

    expect([backend.orders, store.removedWorktrees, workspace.sessionsOf('/code/julka')]).toEqual([
      [{ session: 1, order: { type: 'stop' } }],
      [{ project: '/code/julka', folder: created.path }],
      []
    ]);
  });

  it('stops the agents of a worktree before git refuses to remove it', async () => {
    const { backend, store, workspace } = setup();
    await workspace.addProject('/code/julka');
    await settled();
    const created = { path: '/code/worktrees/julka/fix-1-x', branch: 'fix/#1-x', main: false };
    backend.worktrees = [created];
    await workspace.startClaudeInNew('/code/julka', created);
    store.worktreeRefusal = 'git refused: contains modified or untracked files';

    await expect(workspace.removeWorktree('/code/julka', created.path)).rejects.toThrow(
      'contains modified or untracked files'
    );
    expect([backend.orders, workspace.sessionsOf('/code/julka')]).toEqual([
      [{ session: 1, order: { type: 'stop' } }],
      []
    ]);
  });

  it('says why git kept a worktree', async () => {
    const { store, workspace } = setup();
    await workspace.addProject('/code/julka');
    store.worktreeRefusal = 'git refused: contains modified or untracked files';

    await expect(
      workspace.removeWorktree('/code/julka', '/code/worktrees/julka/fix-1-x')
    ).rejects.toThrow('contains modified or untracked files');
  });

  it('starts a session in a worktree where none is open', async () => {
    const { backend, workspace } = setup();
    await workspace.addProject('/code/julka');
    await settled();
    const created = { path: '/code/worktrees/julka/fix-1-x', branch: 'fix/#1-x', main: false };
    backend.worktrees = [created];

    const started = await workspace.openOrStartIn('/code/julka', created);

    expect([started === workspace.currentSession, backend.started.length]).toEqual([true, 1]);
  });

  it('starts a session in a worktree it just created even when the history cannot load', async () => {
    const { backend, workspace } = setup();
    await workspace.addProject('/code/julka');
    await settled();
    backend.listFailure = 'claude not found';
    const created = { path: '/code/worktrees/julka/fix-1-x', branch: 'fix/#1-x', main: false };

    await workspace.startClaudeInNew('/code/julka', created);

    expect(backend.started.map((start) => start.workingDir)).toEqual([created.path]);
  });

  it('starts no session in a folder that is not a worktree of the project', async () => {
    const { backend, workspace } = setup();
    backend.worktrees = [{ path: '/code/julka/worktrees/56064', branch: null, main: false }];
    await workspace.addProject('/code/julka');
    await settled();

    await expect(
      workspace.startClaudeIn('/code/julka', '/code/julka/worktrees/old')
    ).rejects.toThrow('This worktree no longer exists');
    expect(backend.started).toEqual([]);
  });

  it('shows a past session as resuming until its agent answers', async () => {
    const { workspace } = await withPast('Fix the build');

    const opening = workspace.openPast('/code/julka', 's-1');

    expect(workspace.isResuming('s-1')).toBe(true);
    expect(workspace.currentPast?.id).toBe('s-1');
    await opening;
    expect(workspace.isResuming('s-1')).toBe(false);
  });

  it('keeps why a past session could not be resumed so it can be retried', async () => {
    const { backend, workspace } = await withPast('Fix the build');
    backend.failure = 'npx not found';

    await workspace.openPast('/code/julka', 's-1');

    expect(workspace.resumeFailureOf('s-1')).toBe('npx not found');
    expect(workspace.currentPast?.id).toBe('s-1');
    backend.failure = null;
    await workspace.openPast('/code/julka', 's-1');
    expect(workspace.resumeFailureOf('s-1')).toBeNull();
    expect(workspace.currentSession).not.toBeNull();
  });

  it('stops a past session the user left while it was resuming', async () => {
    const { backend, registry, workspace } = await withPast('Fix the build');

    const opening = workspace.openPast('/code/julka', 's-1');
    workspace.select('/code/julka');
    await opening;
    await settled();

    expect(backend.orders).toEqual([{ session: 1, order: { type: 'stop' } }]);
    expect(registry.sessions.size).toBe(0);
    expect(workspace.currentSession).toBeNull();
  });

  it('closes a past session the user only looked at once they go elsewhere', async () => {
    const { backend, registry, workspace } = await withPast('Fix the build');
    await workspace.openPast('/code/julka', 's-1');

    workspace.select('/code/julka');
    await settled();

    expect(backend.orders).toEqual([{ session: 1, order: { type: 'stop' } }]);
    expect(registry.sessions.size).toBe(0);
  });

  it('keeps a past session the user wrote in when they go elsewhere', async () => {
    const { backend, workspace } = await withPast('Fix the build');
    await workspace.openPast('/code/julka', 's-1');
    const resumed = workspace.currentSession;
    if (resumed === null) throw new Error('the session should be open');
    resumed.draft = 'Go on';
    await resumed.send();

    workspace.select('/code/julka');
    await settled();

    expect(backend.orders.map((sent) => sent.order.type)).toEqual(['send_prompt']);
    expect(workspace.sessionsOf('/code/julka')).toEqual([resumed]);
  });

  it('keeps a past session with an unsent draft when the user goes elsewhere', async () => {
    const { backend, workspace } = await withPast('Fix the build');
    await workspace.openPast('/code/julka', 's-1');
    const resumed = workspace.currentSession;
    if (resumed === null) throw new Error('the session should be open');
    resumed.draft = 'Go on';

    workspace.select('/code/julka');
    await settled();

    expect(backend.orders).toEqual([]);
    expect(workspace.sessionsOf('/code/julka')).toEqual([resumed]);
  });

  it('keeps a looked at session open when it cannot be stopped', async () => {
    const { backend, workspace } = await withPast('Fix the build');
    await workspace.openPast('/code/julka', 's-1');
    backend.failure = 'agent not answering';

    workspace.select('/code/julka');
    await settled();

    expect(workspace.sessionsOf('/code/julka')).toHaveLength(1);
  });

  it('does not call a resume failed when the left session cannot be stopped', async () => {
    const { backend, workspace } = await withPast('Fix the build');
    const opening = workspace.openPast('/code/julka', 's-1');
    workspace.select('/code/julka');
    backend.failure = 'agent not answering';
    await opening;

    expect(workspace.resumeFailureOf('s-1')).toBeNull();
    expect(workspace.sessionsOf('/code/julka')).toHaveLength(1);
  });

  it('stops a past session opened twice only once when the user leaves', async () => {
    const { backend, workspace } = await withPast('Fix the build');
    const first = workspace.openPast('/code/julka', 's-1');
    const second = workspace.openPast('/code/julka', 's-1');
    workspace.select('/code/julka');
    await Promise.all([first, second]);
    await settled();

    expect(backend.orders).toEqual([{ session: 1, order: { type: 'stop' } }]);
  });

  it('shows the resume of a past session missing from the loaded list', async () => {
    const { workspace } = await withPast('Fix the build');

    const opening = workspace.openPast('/code/julka', 's-unknown');

    expect(workspace.currentPast).toEqual({
      id: 's-unknown',
      cwd: '/code/julka',
      title: null,
      updatedAt: null
    });
    await opening;
  });

  it('opens an already running past session without resuming it again', async () => {
    const { backend, workspace } = await withPast('Fix the build');
    const running = await workspace.startClaude('s-1');
    workspace.select('/code/julka');

    await workspace.openPast('/code/julka', 's-1');

    expect(backend.started).toHaveLength(1);
    expect(workspace.currentSession).toBe(running);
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
