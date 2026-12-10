import { SvelteMap } from 'svelte/reactivity';
import type { Backend } from '#lib/backend/backend.js';
import type { PastSession, ProjectHistory, SessionId, SessionUpdate } from '#lib/bindings.js';
import { Session } from './session.svelte.js';
import { needsAttention } from './status.js';

export function randomSessionId(): SessionId {
  return crypto.getRandomValues(new Uint32Array(1))[0];
}

export class SessionRegistry {
  readonly sessions = new SvelteMap<SessionId, Session>();
  readonly needingAttention = $derived(
    [...this.sessions.values()].filter((session) => needsAttention(session.conversation))
  );

  constructor(
    private readonly backend: Backend,
    private readonly newId: () => SessionId = randomSessionId
  ) {}

  connect(): Promise<() => void> {
    return this.backend.onSessionUpdate((update) => this.route(update));
  }

  create(workingDir: string, resumed: PastSession | null = null): Session {
    const session = new Session(this.newId(), workingDir, this.backend, resumed);
    if (this.sessions.has(session.id)) {
      throw new Error(`session ${session.id} is already running`);
    }
    this.sessions.set(session.id, session);
    return session;
  }

  async begin(session: Session): Promise<void> {
    try {
      await this.backend.startSession(session.id, session.workingDir, session.resumedId);
    } catch (error) {
      this.sessions.delete(session.id);
      throw error;
    }
  }

  listPast(workingDir: string): Promise<ProjectHistory> {
    return this.backend.listSessions(workingDir);
  }

  forget(session: SessionId): void {
    this.sessions.delete(session);
  }

  private route(update: SessionUpdate): void {
    this.sessions.get(update.session)?.apply(update.change);
  }
}
