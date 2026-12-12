import { SvelteMap, SvelteSet } from 'svelte/reactivity';
import type { ProjectStore } from '#lib/backend/backend.js';
import type { PastSession, Project, SessionId, Worktree } from '#lib/bindings.js';
import type { SessionRegistry } from '#lib/sessions/registry.svelte.js';
import type { Session } from '#lib/sessions/session.svelte.js';
import { OpenSessions } from './open-sessions.svelte.js';
import { PastSessions } from './past-sessions.svelte.js';
import { ProjectFolding } from './folding.svelte.js';
import { View } from './view.svelte.js';
import {
  folderLabel,
  sessionGroups,
  sessionRows,
  type SessionGroup,
  type SessionRow,
  type StartingRow
} from './sidebar.js';
import { samePath, shortenPath } from './paths.js';

type Start = { path: string; folder: string; from: string };

export type Location = {
  project: string;
  worktree: string | null;
  branch: string | null;
  path: string;
};

export class Workspace {
  projects = $state<Project[]>([]);
  home = $state<string | null>(null);
  private readonly view = new View();
  private readonly folding = new ProjectFolding();
  private readonly resuming = new SvelteMap<string, Promise<Session>>();
  private readonly removing = new SvelteSet<string>();
  private readonly closing = new SvelteSet<SessionId>();
  private readonly launching = new SvelteSet<SessionId>();
  private readonly resumeFailures = new SvelteMap<string, string>();
  private readonly onlyLookedAt = new SvelteSet<SessionId>();
  private readonly starts = new SvelteMap<number, Start>();
  private nextStart = 0;
  readonly current = $derived(
    this.projects.find((project) => project.path === this.view.project) ?? null
  );

  private readonly history: PastSessions;
  private readonly open: OpenSessions;

  constructor(
    private readonly registry: SessionRegistry,
    private readonly store: ProjectStore
  ) {
    this.history = new PastSessions(registry, (path) =>
      this.projects.some((project) => project.path === path)
    );
    this.open = new OpenSessions(registry);
  }

  get currentSession(): Session | null {
    return this.view.session === null
      ? null
      : (this.registry.sessions.get(this.view.session) ?? null);
  }

  get currentPast(): PastSession | null {
    if (this.view.past === null || this.view.project === null) return null;
    return this.pastSession(this.view.project, this.view.past);
  }

  get location(): Location | null {
    const project = this.current;
    if (project === null) return null;
    const folder = this.currentSession?.workingDir ?? this.currentPast?.cwd ?? project.path;
    const { name, head } = folderLabel(folder, this.history.worktreesOf(project.path));
    const inWorktree = !samePath(folder, project.path) && head !== null;
    return {
      project: project.name,
      worktree: inWorktree ? name : null,
      branch: head,
      path: folder
    };
  }

  async load(): Promise<void> {
    try {
      this.projects = await this.store.list();
    } finally {
      await this.takeBackRunningSessions();
    }
  }

  private async takeBackRunningSessions(): Promise<void> {
    const projectOf = (folder: string) =>
      this.projects.find((known) => samePath(known.path, folder));
    const adopted = await this.registry.adoptRunning(
      (known) => projectOf(known.project) !== undefined
    );
    for (const session of adopted) {
      this.open.add(projectOf(session.project)?.path ?? session.project, session.id);
    }
  }

  async addProject(path: string): Promise<void> {
    const project = await this.store.add(path);
    if (!this.projects.some((known) => known.path === project.path)) {
      this.projects.push(project);
    }
    this.select(project.path);
  }

  async removeProject(path: string): Promise<void> {
    this.removing.add(path);
    try {
      await this.removeProjectSessions(path);
    } finally {
      this.removing.delete(path);
    }
  }

  private async removeProjectSessions(path: string): Promise<void> {
    const sessions = this.sessionsOf(path);
    const stops = await Promise.allSettled(sessions.map(stopIfRunning));
    sessions
      .filter((_, index) => stops[index].status === 'fulfilled')
      .forEach((session) => this.forget(path, session.id));
    const refused = stops.find((stop) => stop.status === 'rejected');
    if (refused) {
      throw refused.reason;
    }
    await this.store.remove(path);
    this.projects = this.projects.filter((project) => project.path !== path);
    this.open.forgetProject(path);
    this.history.forget(path);
    if (this.view.project === path) {
      this.view.clear();
    }
  }

  select(path: string): void {
    this.leave(null);
    this.folding.unfold(path);
    this.view.showProject(path);
    void this.refreshPast(path);
  }

  clickProject(path: string): void {
    if (this.view.showsProjectAlone(path)) {
      this.toggleProject(path);
    } else {
      this.select(path);
    }
  }

  toggleProject(path: string): void {
    this.folding.toggle(path);
  }

  isFolded(path: string): boolean {
    return this.folding.isFolded(path);
  }

  openSession(id: SessionId): void {
    const path = this.open.projectOf(id);
    if (path !== undefined) {
      if (path !== this.view.project) {
        void this.refreshPast(path);
      }
      this.leave(id);
      this.view.showSession(path, id);
    }
  }

  isResuming(id: string): boolean {
    return this.resuming.has(id);
  }

  resumeFailureOf(id: string): string | null {
    return this.resumeFailures.get(id) ?? null;
  }

  async openPast(path: string, id: string): Promise<void> {
    this.leave(null);
    this.view.showPast(path, id);
    this.resumeFailures.delete(id);
    const wasRunning = this.sessionsOf(path).some((session) => session.runs(id));
    const session = await this.resume(path, this.pastSession(path, id)).catch((error: unknown) => {
      this.resumeFailures.set(id, error instanceof Error ? error.message : String(error));
      return null;
    });
    if (session === null || wasRunning) return;
    if (this.view.session === session.id) {
      this.onlyLookedAt.add(session.id);
    } else {
      await this.closeIfUntouched(session.id);
    }
  }

  displayPath(path: string): string {
    return shortenPath(path, this.home);
  }

  sessionsOf(path: string): Session[] {
    return this.open.of(path);
  }

  pastSessionsOf(path: string): PastSession[] | null {
    return this.history.of(path);
  }

  rowsOf(path: string): SessionRow[] {
    return sessionRows(this.startingRows(path), this.sessionsOf(path), this.history.of(path) ?? []);
  }

  groupsOf(path: string, searching = false): SessionGroup[] {
    return sessionGroups(path, this.visibleRows(path, searching), this.history.worktreesOf(path));
  }

  async loadPastForSearch(): Promise<void> {
    const unloaded = this.projects.filter((project) => !this.history.wasAsked(project.path));
    await Promise.all(unloaded.map((project) => this.refreshPast(project.path)));
  }

  private visibleRows(path: string, searching: boolean): SessionRow[] {
    const showsPast =
      (searching || path === this.view.project) && this.history.failureOf(path) === null;
    return this.rowsOf(path).filter((row) => row.kind !== 'past' || showsPast);
  }

  get startingInView(): boolean {
    const view = this.view.key();
    return [...this.starts.values()].some((start) => start.from === view);
  }

  private startingRows(path: string): StartingRow[] {
    return [...this.starts]
      .filter(([, start]) => start.path === path)
      .reverse()
      .map(([start, { folder }]) => ({ kind: 'starting', start, folder }));
  }

  hasLoadedPast(path: string): boolean {
    return this.history.hasLoaded(path);
  }

  pastFailureOf(path: string): string | null {
    return this.history.failureOf(path);
  }

  refreshPast(path: string): Promise<void> {
    return this.history.refresh(path);
  }

  async startClaude(resume: string | null = null): Promise<Session> {
    const project = this.current;
    if (project === null) {
      throw new Error('No project is selected');
    }
    return resume === null
      ? this.launch(project.path, null)
      : this.resume(project.path, this.pastSession(project.path, resume));
  }

  async removeWorktree(path: string, folder: string): Promise<void> {
    const working = this.sessionsOf(path).filter((session) => samePath(session.workingDir, folder));
    await this.store.removeWorktree(path, folder);
    for (const session of working) {
      await this.stopAndForget(session.id);
    }
    await this.refreshPast(path);
  }

  async openWorktree(path: string, folder: string): Promise<void> {
    const worktree = this.history.worktreesOf(path).find((known) => samePath(known.path, folder));
    if (worktree === undefined) {
      throw new Error('This worktree no longer exists');
    }
    await this.openOrStartIn(path, worktree);
  }

  async openOrStartIn(path: string, worktree: Worktree): Promise<Session | null> {
    const open = this.sessionsOf(path).find(
      (session) =>
        samePath(session.workingDir, worktree.path) && session.conversation.outcome === 'running'
    );
    if (open !== undefined) {
      this.openSession(open.id);
      return null;
    }
    const latest = this.history.of(path)?.find((past) => samePath(past.cwd, worktree.path));
    if (latest !== undefined) {
      await this.openPast(path, latest.id);
      return null;
    }
    return this.startClaudeInNew(path, worktree);
  }

  startClaudeInNew(path: string, worktree: Worktree): Promise<Session> {
    this.history.remember(path, worktree);
    void this.history.refresh(path);
    return this.startClaudeIn(path, worktree.path);
  }

  async startClaudeIn(path: string, folder: string): Promise<Session> {
    const known = this.history.worktreesOf(path);
    if (!known.some((worktree) => samePath(worktree.path, folder))) {
      throw new Error('This worktree no longer exists');
    }
    this.select(path);
    return this.launch(path, null, folder);
  }

  async restart(id: SessionId): Promise<Session> {
    const ended = this.registry.sessions.get(id);
    const path = this.open.projectOf(id);
    if (ended === undefined || path === undefined) {
      throw new Error('This session is no longer open');
    }
    await this.closeSession(id);
    this.select(path);
    const agentSessionId = ended.agentSessionId;
    return agentSessionId === null
      ? this.startClaude()
      : this.resume(path, {
          id: agentSessionId,
          cwd: ended.workingDir,
          title: ended.title,
          updatedAt: null
        });
  }

  async closeSession(id: SessionId): Promise<void> {
    if (this.launching.has(id)) {
      throw new Error('Claude is still starting this session');
    }
    if (this.closing.has(id)) return;
    this.closing.add(id);
    try {
      await this.stopAndForget(id);
    } finally {
      this.closing.delete(id);
    }
  }

  private async stopAndForget(id: SessionId): Promise<void> {
    const session = this.registry.sessions.get(id);
    if (session) {
      await stopIfRunning(session);
    }
    const path = this.open.projectOf(id);
    this.registry.forget(id);
    if (path === undefined) return;
    this.forget(path, id);
    void this.refreshPast(path);
  }

  private async resume(path: string, past: PastSession): Promise<Session> {
    const alreadyOpen = this.sessionsOf(path).find((session) => session.runs(past.id));
    if (alreadyOpen) {
      this.openSession(alreadyOpen.id);
      return alreadyOpen;
    }
    const pending = this.resuming.get(past.id) ?? this.launch(path, past);
    this.resuming.set(past.id, pending);
    try {
      return await pending;
    } finally {
      this.resuming.delete(past.id);
    }
  }

  private async launch(
    path: string,
    past: PastSession | null,
    folder = past?.cwd ?? path
  ): Promise<Session> {
    const startedFrom = this.view.key();
    const session = this.registry.create(folder, past, path);
    const start = past === null ? this.markStarting(path, folder, startedFrom) : null;
    this.launching.add(session.id);
    try {
      await this.registry.begin(session);
    } finally {
      this.launching.delete(session.id);
      if (start !== null) this.starts.delete(start);
    }
    if (this.removing.has(path) || !this.projects.some((known) => known.path === path)) {
      await stopIfRunning(session);
      this.registry.forget(session.id);
      throw new Error('The project was removed while Claude was starting');
    }
    if (!this.registry.sessions.has(session.id)) {
      throw new Error('The session was closed while Claude was starting');
    }
    this.open.add(path, session.id);
    if (this.view.key() === startedFrom) {
      this.openSession(session.id);
    }
    return session;
  }

  private markStarting(path: string, folder: string, from: string): number {
    const start = ++this.nextStart;
    this.starts.set(start, { path, folder, from });
    return start;
  }

  private leave(next: SessionId | null): void {
    const current = this.view.session;
    if (current === null || current === next || !this.onlyLookedAt.has(current)) return;
    this.onlyLookedAt.delete(current);
    void this.closeIfUntouched(current);
  }

  private async closeIfUntouched(id: SessionId): Promise<void> {
    if (this.registry.sessions.get(id)?.touched === true) return;
    await this.closeSession(id).catch(() => undefined);
  }

  private forget(path: string, id: SessionId): void {
    this.registry.forget(id);
    this.onlyLookedAt.delete(id);
    this.open.remove(path, id);
    this.view.dropSession(id);
  }

  private pastSession(path: string, resume: string): PastSession {
    const known = this.history.find(path, resume);
    return known ?? { id: resume, cwd: path, title: null, updatedAt: null };
  }
}

async function stopIfRunning(session: Session): Promise<void> {
  if (session.conversation.outcome !== 'running') return;
  if (!(await session.stop())) {
    throw new Error(session.failure ?? 'Claude could not be stopped');
  }
}
