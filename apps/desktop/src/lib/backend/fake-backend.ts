import type {
  PastSession,
  ProjectHistory,
  SessionId,
  SessionOrder,
  SessionUpdate,
  Worktree
} from '#lib/bindings.js';
import type { Backend } from './backend.js';

export class FakeBackend implements Backend {
  started: { session: SessionId; workingDir: string; resume: string | null }[] = [];
  pastSessions: PastSession[] = [];
  worktrees: Worktree[] = [];
  listed: string[] = [];
  orders: { session: SessionId; order: SessionOrder }[] = [];
  failure: string | null = null;
  private listener: ((update: SessionUpdate) => void) | null = null;

  startSession(session: SessionId, workingDir: string, resume: string | null): Promise<void> {
    this.started.push({ session, workingDir, resume });
    return this.settle();
  }

  async listSessions(workingDir: string): Promise<ProjectHistory> {
    this.listed.push(workingDir);
    await this.settle();
    return { worktrees: this.worktrees, sessions: this.pastSessions };
  }

  failingOrders: SessionId[] = [];

  orderSession(session: SessionId, order: SessionOrder): Promise<void> {
    this.orders.push({ session, order });
    if (this.failingOrders.includes(session)) {
      return Promise.reject(new Error(`session ${session} cannot be stopped`));
    }
    return this.settle();
  }

  onSessionUpdate(listener: (update: SessionUpdate) => void): Promise<() => void> {
    this.listener = listener;
    return Promise.resolve(() => {
      this.listener = null;
    });
  }

  publish(update: SessionUpdate): void {
    this.listener?.(update);
  }

  private settle(): Promise<void> {
    return this.failure === null ? Promise.resolve() : Promise.reject(new Error(this.failure));
  }
}
