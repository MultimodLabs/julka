import { SvelteMap } from 'svelte/reactivity';
import type { ProjectStore } from '#lib/backend/backend.js';
import type { PastSession, Project, SessionId } from '#lib/bindings.js';
import type { SessionRegistry } from '#lib/sessions/registry.svelte.js';
import type { Session } from '#lib/sessions/session.svelte.js';
import { shortenPath } from './paths.js';

export class Workspace {
  projects = $state<Project[]>([]);
  home = $state<string | null>(null);
  private selected = $state<string | null>(null);
  private readonly sessions = new SvelteMap<string, SessionId>();
  readonly current = $derived(
    this.projects.find((project) => project.path === this.selected) ?? null
  );

  constructor(
    private readonly registry: SessionRegistry,
    private readonly store: ProjectStore
  ) {}

  async load(): Promise<void> {
    this.projects = await this.store.list();
  }

  async addProject(path: string): Promise<void> {
    const project = await this.store.add(path);
    if (!this.projects.some((known) => known.path === project.path)) {
      this.projects.push(project);
    }
    this.selected = project.path;
  }

  async removeProject(path: string): Promise<void> {
    const session = this.sessionOf(path);
    if (session) {
      await stopIfRunning(session);
      this.registry.forget(session.id);
    }
    await this.store.remove(path);
    this.projects = this.projects.filter((project) => project.path !== path);
    this.sessions.delete(path);
    if (this.selected === path) {
      this.selected = null;
    }
  }

  select(path: string): void {
    this.selected = path;
  }

  displayPath(path: string): string {
    return shortenPath(path, this.home);
  }

  sessionOf(path: string): Session | null {
    const id = this.sessions.get(path);
    return id === undefined ? null : (this.registry.sessions.get(id) ?? null);
  }

  async pastSessions(): Promise<PastSession[]> {
    const project = this.current;
    return project === null ? [] : this.registry.listPast(project.path);
  }

  async startClaude(resume: string | null = null): Promise<Session> {
    const project = this.current;
    if (project === null) {
      throw new Error('No project is selected');
    }
    const previous = this.sessionOf(project.path);
    const session = await this.registry.start(project.path, resume);
    if (!this.projects.some((known) => known.path === project.path)) {
      await stopIfRunning(session);
      this.registry.forget(session.id);
      throw new Error('The project was removed while Claude was starting');
    }
    if (previous) {
      this.registry.forget(previous.id);
    }
    this.sessions.set(project.path, session.id);
    return session;
  }
}

async function stopIfRunning(session: Session): Promise<void> {
  if (session.conversation.outcome !== 'running') return;
  if (!(await session.stop())) {
    throw new Error(session.failure ?? 'Claude could not be stopped');
  }
}
