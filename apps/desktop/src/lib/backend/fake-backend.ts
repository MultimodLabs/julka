import type {
  PastSession,
  ProjectHistory,
  RunningSession,
  SessionId,
  SessionOrder,
  SessionUpdate,
  TicketLabel,
  Worktree
} from '#lib/bindings.js';
import type { Backend } from './backend.js';

export class FakeBackend implements Backend {
  started: { session: SessionId; workingDir: string; resume: string | null }[] = [];
  pastSessions: PastSession[] = [];
  worktrees: Worktree[] = [];
  tickets = new Map<string, TicketLabel>();
  listed: string[] = [];
  orders: { session: SessionId; order: SessionOrder }[] = [];
  failure: string | null = null;
  listFailure: string | null = null;
  private listener: ((updates: SessionUpdate[]) => void) | null = null;

  projects: string[] = [];
  running: RunningSession[] = [];

  startSession(
    session: SessionId,
    project: string,
    workingDir: string,
    resume: string | null
  ): Promise<void> {
    this.started.push({ session, workingDir, resume });
    this.projects.push(project);
    return this.settle();
  }

  async listSessions(workingDir: string): Promise<ProjectHistory> {
    this.listed.push(workingDir);
    await this.settle();
    if (this.listFailure !== null) throw new Error(this.listFailure);
    return {
      worktrees: this.worktrees.map((worktree) => ({
        worktree,
        ticket: this.tickets.get(worktree.path) ?? null
      })),
      sessions: this.pastSessions
    };
  }

  failingOrders: SessionId[] = [];

  orderSession(session: SessionId, order: SessionOrder): Promise<void> {
    this.orders.push({ session, order });
    if (this.failingOrders.includes(session)) {
      return Promise.reject(new Error(`session ${session} cannot be stopped`));
    }
    return this.settle();
  }

  onSessionUpdates(listener: (updates: SessionUpdate[]) => void): Promise<() => void> {
    this.listener = listener;
    return Promise.resolve(() => {
      this.listener = null;
    });
  }

  runningSessions(): Promise<RunningSession[]> {
    return Promise.resolve(this.running);
  }

  publish(...updates: (Omit<SessionUpdate, 'seq'> & { seq?: number })[]): void {
    this.listener?.(updates.map((update) => ({ seq: 0, ...update })));
  }

  private settle(): Promise<void> {
    return this.failure === null ? Promise.resolve() : Promise.reject(new Error(this.failure));
  }
}
