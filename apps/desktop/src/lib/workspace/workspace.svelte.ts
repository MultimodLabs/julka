import { SvelteMap, SvelteSet } from 'svelte/reactivity';
import type { ProjectStore } from '#lib/backend/backend.js';
import type { PastSession, Project, SessionId, Worktree } from '#lib/bindings.js';
import type { SessionRegistry } from '#lib/sessions/registry.svelte.js';
import type { Session } from '#lib/sessions/session.svelte.js';
import { folderName, samePath, shortenPath } from './paths.js';

export type SessionRow =
  | { kind: 'open'; session: Session }
  | { kind: 'past'; past: PastSession }
  | { kind: 'starting'; start: number; folder: string };

type Start = { path: string; folder: string; from: string };

export type Location = {
  project: string;
  worktree: string | null;
  branch: string | null;
  path: string;
};

export type SessionGroup = {
  folder: string | null;
  name: string;
  head: string | null;
  rows: SessionRow[];
};

export class Workspace {
  projects = $state<Project[]>([]);
  home = $state<string | null>(null);
  private selected = $state<string | null>(null);
  private selectedSession = $state<SessionId | null>(null);
  private previewed = $state<string | null>(null);
  private readonly open = new SvelteMap<string, SessionId[]>();
  private readonly past = new SvelteMap<string, PastSession[]>();
  private readonly worktrees = new SvelteMap<string, Worktree[]>();
  private readonly pastFailures = new SvelteMap<string, string>();
  private readonly resuming = new SvelteMap<string, Promise<Session>>();
  private readonly removing = new SvelteSet<string>();
  private readonly closing = new SvelteSet<SessionId>();
  private readonly launching = new SvelteSet<SessionId>();
  private readonly resumeFailures = new SvelteMap<string, string>();
  private readonly onlyLookedAt = new SvelteSet<SessionId>();
  private readonly pastRequests = new SvelteMap<string, number>();
  private readonly folded = new SvelteSet<string>();
  private readonly starts = new SvelteMap<number, Start>();
  private nextStart = 0;
  readonly current = $derived(
    this.projects.find((project) => project.path === this.selected) ?? null
  );

  constructor(
    private readonly registry: SessionRegistry,
    private readonly store: ProjectStore
  ) {}

  get currentSession(): Session | null {
    return this.selectedSession === null
      ? null
      : (this.registry.sessions.get(this.selectedSession) ?? null);
  }

  get currentPast(): PastSession | null {
    if (this.previewed === null || this.selected === null) return null;
    return this.pastSession(this.selected, this.previewed);
  }

  get location(): Location | null {
    const project = this.current;
    if (project === null) return null;
    const folder = this.currentSession?.workingDir ?? this.currentPast?.cwd ?? project.path;
    const { name, head } = this.describe(folder, this.worktrees.get(project.path) ?? []);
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
      const path = projectOf(session.project)?.path ?? session.project;
      this.open.set(path, [...(this.open.get(path) ?? []), session.id]);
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
    this.open.delete(path);
    this.past.delete(path);
    this.worktrees.delete(path);
    this.pastFailures.delete(path);
    this.pastRequests.delete(path);
    if (this.selected === path) {
      this.selected = null;
      this.selectedSession = null;
    }
  }

  select(path: string): void {
    this.folded.delete(path);
    this.leave(null);
    this.selected = path;
    this.selectedSession = null;
    this.previewed = null;
    void this.refreshPast(path);
  }

  clickProject(path: string): void {
    const inView =
      this.selected === path && this.selectedSession === null && this.previewed === null;
    if (inView) {
      this.toggleProject(path);
    } else {
      this.select(path);
    }
  }

  toggleProject(path: string): void {
    if (!this.folded.delete(path)) {
      this.folded.add(path);
    }
  }

  isFolded(path: string): boolean {
    return this.folded.has(path);
  }

  openSession(id: SessionId): void {
    const path = this.projectOf(id);
    if (path !== undefined) {
      if (path !== this.selected) {
        void this.refreshPast(path);
      }
      this.leave(id);
      this.selected = path;
      this.selectedSession = id;
      this.previewed = null;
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
    this.selected = path;
    this.selectedSession = null;
    this.previewed = id;
    this.resumeFailures.delete(id);
    const wasRunning = this.sessionsOf(path).some((session) => session.runs(id));
    const session = await this.resume(path, this.pastSession(path, id)).catch((error: unknown) => {
      this.resumeFailures.set(id, error instanceof Error ? error.message : String(error));
      return null;
    });
    if (session === null || wasRunning) return;
    if (this.selectedSession === session.id) {
      this.onlyLookedAt.add(session.id);
    } else {
      await this.closeIfUntouched(session.id);
    }
  }

  displayPath(path: string): string {
    return shortenPath(path, this.home);
  }

  sessionsOf(path: string): Session[] {
    return (this.open.get(path) ?? []).flatMap((id) => this.registry.sessions.get(id) ?? []);
  }

  pastSessionsOf(path: string): PastSession[] | null {
    return this.past.get(path) ?? null;
  }

  rowsOf(path: string): SessionRow[] {
    const opened = this.sessionsOf(path);
    const past = this.past.get(path) ?? [];
    const fresh = opened.filter((session) => !past.some((earlier) => session.runs(earlier.id)));
    const placed: SessionId[] = [];
    const listed = past.flatMap((earlier): SessionRow[] => {
      const session = opened.find((running) => running.runs(earlier.id));
      if (session === undefined) return [{ kind: 'past', past: earlier }];
      if (placed.includes(session.id)) return [];
      placed.push(session.id);
      return [{ kind: 'open', session }];
    });
    return [
      ...this.startingRows(path),
      ...fresh.reverse().map((session): SessionRow => ({ kind: 'open', session })),
      ...listed
    ];
  }

  groupsOf(path: string, searching = false): SessionGroup[] {
    const known = this.worktrees.get(path) ?? [];
    const project: SessionGroup = { folder: null, ...this.describe(path, known), rows: [] };
    const groups = [project];
    for (const row of this.visibleRows(path, searching)) {
      const folder = folderOf(row);
      const group = samePath(folder, path)
        ? project
        : groups.find(
            (candidate) => candidate.folder !== null && samePath(candidate.folder, folder)
          );
      if (group) {
        group.rows.push(row);
      } else {
        groups.push({ folder, ...this.describe(folder, known), rows: [row] });
      }
    }
    return groups;
  }

  async loadPastForSearch(): Promise<void> {
    const unloaded = this.projects.filter((project) => !this.pastRequests.has(project.path));
    await Promise.all(unloaded.map((project) => this.refreshPast(project.path)));
  }

  private visibleRows(path: string, searching: boolean): SessionRow[] {
    const showsPast = (searching || path === this.selected) && !this.pastFailures.has(path);
    return this.rowsOf(path).filter((row) => row.kind !== 'past' || showsPast);
  }

  private describe(folder: string, known: Worktree[]): { name: string; head: string | null } {
    const worktree = known.find((candidate) => samePath(candidate.path, folder));
    const head = worktree === undefined ? null : (worktree.branch ?? 'detached');
    return { name: folderName(folder), head };
  }

  get startingInView(): boolean {
    const view = this.selection();
    return [...this.starts.values()].some((start) => start.from === view);
  }

  private startingRows(path: string): SessionRow[] {
    return [...this.starts]
      .filter(([, start]) => start.path === path)
      .reverse()
      .map(([start, { folder }]) => ({ kind: 'starting', start, folder }));
  }

  hasLoadedPast(path: string): boolean {
    return this.past.has(path);
  }

  pastFailureOf(path: string): string | null {
    return this.pastFailures.get(path) ?? null;
  }

  async refreshPast(path: string): Promise<void> {
    const request = (this.pastRequests.get(path) ?? 0) + 1;
    this.pastRequests.set(path, request);
    const answer = await this.registry.listPast(path).then(
      (history) => history,
      (error: unknown) => ({ failure: error instanceof Error ? error.message : String(error) })
    );
    const stale =
      this.pastRequests.get(path) !== request ||
      !this.projects.some((project) => project.path === path);
    if (stale) return;
    if ('sessions' in answer) {
      this.past.set(path, inKnownOrder(this.past.get(path) ?? [], answer.sessions));
      this.worktrees.set(path, answer.worktrees);
      this.pastFailures.delete(path);
    } else {
      this.pastFailures.set(path, answer.failure);
    }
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

  async startClaudeIn(path: string, folder: string): Promise<Session> {
    const known = this.worktrees.get(path) ?? [];
    if (!known.some((worktree) => samePath(worktree.path, folder))) {
      throw new Error('This worktree no longer exists');
    }
    this.select(path);
    return this.launch(path, null, folder);
  }

  async restart(id: SessionId): Promise<Session> {
    const ended = this.registry.sessions.get(id);
    const path = this.projectOf(id);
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
    const path = this.projectOf(id);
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
    const startedFrom = this.selection();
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
    this.open.set(path, [...(this.open.get(path) ?? []), session.id]);
    if (this.selection() === startedFrom) {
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
    const current = this.selectedSession;
    if (current === null || current === next || !this.onlyLookedAt.has(current)) return;
    this.onlyLookedAt.delete(current);
    void this.closeIfUntouched(current);
  }

  private async closeIfUntouched(id: SessionId): Promise<void> {
    if (this.registry.sessions.get(id)?.touched === true) return;
    await this.closeSession(id).catch(() => undefined);
  }

  private selection(): string {
    return `${this.selected}|${this.selectedSession}|${this.previewed}`;
  }

  private forget(path: string, id: SessionId): void {
    this.registry.forget(id);
    this.onlyLookedAt.delete(id);
    this.open.set(
      path,
      (this.open.get(path) ?? []).filter((open) => open !== id)
    );
    if (this.selectedSession === id) {
      this.selectedSession = null;
    }
  }

  private projectOf(id: SessionId): string | undefined {
    return [...this.open].find(([, ids]) => ids.includes(id))?.[0];
  }

  private pastSession(path: string, resume: string): PastSession {
    const known = this.past.get(path)?.find((past) => past.id === resume);
    return known ?? { id: resume, cwd: path, title: null, updatedAt: null };
  }
}

function folderOf(row: SessionRow): string {
  if (row.kind === 'open') return row.session.workingDir;
  return row.kind === 'past' ? row.past.cwd : row.folder;
}

function inKnownOrder(known: PastSession[], listed: PastSession[]): PastSession[] {
  const unknown = listed.filter((past) => !known.some((seen) => seen.id === past.id));
  const kept = known.flatMap((seen) => listed.find((past) => past.id === seen.id) ?? []);
  return [...unknown, ...kept];
}

async function stopIfRunning(session: Session): Promise<void> {
  if (session.conversation.outcome !== 'running') return;
  if (!(await session.stop())) {
    throw new Error(session.failure ?? 'Claude could not be stopped');
  }
}
