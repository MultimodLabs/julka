import type { SessionId } from '#lib/bindings.js';

export class View {
  private shownProject = $state<string | null>(null);
  private shownSession = $state<SessionId | null>(null);
  private shownPast = $state<string | null>(null);

  get project(): string | null {
    return this.shownProject;
  }

  get session(): SessionId | null {
    return this.shownSession;
  }

  get past(): string | null {
    return this.shownPast;
  }

  showProject(path: string): void {
    this.show(path, null, null);
  }

  showSession(path: string, id: SessionId): void {
    this.show(path, id, null);
  }

  showPast(path: string, id: string): void {
    this.show(path, null, id);
  }

  dropSession(id: SessionId): void {
    if (this.shownSession === id) {
      this.shownSession = null;
    }
  }

  clear(): void {
    this.show(null, null, null);
  }

  showsProjectAlone(path: string): boolean {
    return this.shownProject === path && this.shownSession === null && this.shownPast === null;
  }

  key(): string {
    return JSON.stringify([this.shownProject, this.shownSession, this.shownPast]);
  }

  private show(project: string | null, session: SessionId | null, past: string | null): void {
    this.shownProject = project;
    this.shownSession = session;
    this.shownPast = past;
  }
}
