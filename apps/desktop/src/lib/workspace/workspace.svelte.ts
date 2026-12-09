import { SvelteMap, SvelteSet } from 'svelte/reactivity';
import type { ProjectStore } from '#lib/backend/backend.js';
import type { PastSession, Project, SessionId } from '#lib/bindings.js';
import type { SessionRegistry } from '#lib/sessions/registry.svelte.js';
import type { Session } from '#lib/sessions/session.svelte.js';
import { shortenPath } from './paths.js';

export class Workspace {
  projects = $state<Project[]>([]);
  home = $state<string | null>(null);
  private selected = $state<string | null>(null);
  private selectedSession = $state<SessionId | null>(null);
  private readonly open = new SvelteMap<string, SessionId[]>();
  private readonly lastViewed = new SvelteMap<string, SessionId>();
  private readonly past = new SvelteMap<string, PastSession[]>();
  private readonly pastFailures = new SvelteMap<string, string>();
  private readonly resuming = new SvelteMap<string, Promise<Session>>();
  private readonly removing = new SvelteSet<string>();
  private readonly closing = new SvelteSet<SessionId>();
  private readonly pastRequests = new SvelteMap<string, number>();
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

  async load(): Promise<void> {
    this.projects = await this.store.list();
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
    this.pastFailures.delete(path);
    this.pastRequests.delete(path);
    this.lastViewed.delete(path);
    if (this.selected === path) {
      this.selected = null;
      this.selectedSession = null;
    }
  }

  select(path: string): void {
    if (this.selected !== path) {
      this.selected = path;
      this.selectedSession = this.viewedIn(path);
    }
    void this.refreshPast(path);
  }

  openSession(id: SessionId): void {
    const path = this.projectOf(id);
    if (path !== undefined) {
      this.selected = path;
      this.selectedSession = id;
      this.lastViewed.set(path, id);
    }
  }

  displayPath(path: string): string {
    return shortenPath(path, this.home);
  }

  sessionsOf(path: string): Session[] {
    return (this.open.get(path) ?? []).flatMap((id) => this.registry.sessions.get(id) ?? []);
  }

  pastSessionsOf(path: string): PastSession[] | null {
    const opened = this.sessionsOf(path);
    return (
      this.past.get(path)?.filter((past) => !opened.some((session) => session.runs(past.id))) ??
      null
    );
  }

  pastFailureOf(path: string): string | null {
    return this.pastFailures.get(path) ?? null;
  }

  async refreshPast(path: string): Promise<void> {
    const request = (this.pastRequests.get(path) ?? 0) + 1;
    this.pastRequests.set(path, request);
    const answer = await this.registry.listPast(path).then(
      (sessions) => ({ sessions }),
      (error: unknown) => ({ failure: error instanceof Error ? error.message : String(error) })
    );
    const stale =
      this.pastRequests.get(path) !== request ||
      !this.projects.some((project) => project.path === path);
    if (stale) return;
    if ('sessions' in answer) {
      this.past.set(path, answer.sessions);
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
      : this.resume(path, { id: agentSessionId, title: ended.title, updatedAt: null });
  }

  async closeSession(id: SessionId): Promise<void> {
    const session = this.registry.sessions.get(id);
    if (session) {
      this.closing.add(id);
      await stopIfRunning(session).finally(() => this.closing.delete(id));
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

  private async launch(path: string, past: PastSession | null): Promise<Session> {
    const session = await this.registry.start(path, past);
    if (this.removing.has(path) || !this.projects.some((known) => known.path === path)) {
      await stopIfRunning(session);
      this.registry.forget(session.id);
      throw new Error('The project was removed while Claude was starting');
    }
    if (this.closing.has(session.id) || !this.registry.sessions.has(session.id)) {
      throw new Error('The session was closed while Claude was starting');
    }
    this.open.set(path, [...(this.open.get(path) ?? []), session.id]);
    if (this.selected === path) {
      this.openSession(session.id);
    }
    return session;
  }

  private forget(path: string, id: SessionId): void {
    this.registry.forget(id);
    this.open.set(
      path,
      (this.open.get(path) ?? []).filter((open) => open !== id)
    );
    if (this.selectedSession === id) {
      this.selectedSession = this.viewedIn(path);
    }
  }

  private viewedIn(path: string): SessionId | null {
    const open = this.open.get(path) ?? [];
    const viewed = this.lastViewed.get(path);
    return viewed !== undefined && open.includes(viewed) ? viewed : (open.at(-1) ?? null);
  }

  private projectOf(id: SessionId): string | undefined {
    return [...this.open].find(([, ids]) => ids.includes(id))?.[0];
  }

  private pastSession(path: string, resume: string): PastSession {
    const known = this.past.get(path)?.find((past) => past.id === resume);
    return known ?? { id: resume, title: null, updatedAt: null };
  }
}

async function stopIfRunning(session: Session): Promise<void> {
  if (session.conversation.outcome !== 'running') return;
  if (!(await session.stop())) {
    throw new Error(session.failure ?? 'Claude could not be stopped');
  }
}
