import { SvelteMap } from 'svelte/reactivity';
import type { Backend } from '#lib/backend/backend.js';
import type {
  PastSession,
  ProjectHistory,
  RunningSession,
  SessionId,
  SessionUpdate
} from '#lib/bindings.js';
import { Session } from './session.svelte.js';
import { needsAttention } from './status.js';

export function randomSessionId(): SessionId {
  return crypto.getRandomValues(new Uint32Array(1))[0];
}

export class SessionRegistry {
  readonly sessions = new SvelteMap<SessionId, Session>();
  private readonly seen = new SvelteMap<SessionId, number>();
  private readonly early = new SvelteMap<SessionId, SessionUpdate[]>();
  private takingBack = true;
  readonly needingAttention = $derived(
    [...this.sessions.values()].filter((session) => needsAttention(session.conversation))
  );

  constructor(
    private readonly backend: Backend,
    private readonly newId: () => SessionId = randomSessionId
  ) {}

  connect(): Promise<() => void> {
    return this.backend.onSessionUpdates((updates) =>
      updates.forEach((update) => this.route(update))
    );
  }

  create(workingDir: string, resumed: PastSession | null = null, project = workingDir): Session {
    return this.keep(new Session(this.newId(), workingDir, this.backend, resumed, project));
  }

  async adoptRunning(keep: (known: RunningSession) => boolean = () => true): Promise<Session[]> {
    try {
      const running = await this.backend.runningSessions();
      const unknown = running.filter((known) => !this.sessions.has(known.id));
      unknown
        .filter((known) => !keep(known))
        .forEach((known) => void this.backend.orderSession(known.id, { type: 'stop' }));
      return unknown.filter(keep).map((known) => this.adopt(known));
    } finally {
      this.takingBack = false;
      this.early.clear();
    }
  }

  private adopt(known: RunningSession): Session {
    const resumed =
      known.resumed === null
        ? null
        : { id: known.resumed, cwd: known.workingDir, title: null, updatedAt: null };
    const session = this.keep(
      new Session(known.id, known.workingDir, this.backend, resumed, known.project)
    );
    known.changes.forEach((change) => session.apply(change));
    this.seen.set(known.id, known.seq);
    (this.early.get(known.id) ?? []).forEach((update) => this.deliver(session, update));
    return session;
  }

  private keep(session: Session): Session {
    if (this.sessions.has(session.id)) {
      throw new Error(`session ${session.id} is already running`);
    }
    this.sessions.set(session.id, session);
    return session;
  }

  async begin(session: Session): Promise<void> {
    try {
      await this.backend.startSession(
        session.id,
        session.project,
        session.workingDir,
        session.resumedId
      );
    } catch (error) {
      this.forget(session.id);
      throw error;
    }
  }

  listPast(workingDir: string): Promise<ProjectHistory> {
    return this.backend.listSessions(workingDir);
  }

  forget(session: SessionId): void {
    this.sessions.delete(session);
    this.seen.delete(session);
  }

  private route(update: SessionUpdate): void {
    const session = this.sessions.get(update.session);
    if (session !== undefined) {
      this.deliver(session, update);
    } else if (this.takingBack) {
      this.early.set(update.session, [...(this.early.get(update.session) ?? []), update]);
    }
  }

  private deliver(session: Session, update: SessionUpdate): void {
    const seen = this.seen.get(session.id) ?? 0;
    if (update.seq !== 0 && update.seq <= seen) return;
    if (update.seq > seen) this.seen.set(session.id, update.seq);
    session.apply(update.change);
  }
}
