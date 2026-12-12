import type {
  ForgeAddress,
  PullRequest,
  Ticket,
  TicketPlan,
  TicketWork,
  Worktree,
  ProjectHistory,
  Project,
  RunningSession,
  SessionId,
  SessionOrder,
  SessionUpdate
} from '#lib/bindings.js';

export interface Backend {
  startSession(
    session: SessionId,
    project: string,
    workingDir: string,
    resume: string | null
  ): Promise<void>;
  runningSessions(): Promise<RunningSession[]>;
  listSessions(workingDir: string): Promise<ProjectHistory>;
  orderSession(session: SessionId, order: SessionOrder): Promise<void>;
  onSessionUpdates(listener: (updates: SessionUpdate[]) => void): Promise<() => void>;
}

export interface Folders {
  pick(): Promise<string | null>;
  home(): Promise<string>;
}

export interface ProjectStore {
  list(): Promise<Project[]>;
  add(path: string): Promise<Project>;
  remove(path: string): Promise<void>;
  removeWorktree(project: string, folder: string): Promise<void>;
}

export interface ForgeLocator {
  locate(project: string): Promise<ForgeAddress | null>;
}

export interface ForgeLists {
  tickets(project: string): Promise<Ticket[]>;
  pullRequests(project: string): Promise<PullRequest[]>;
}

export interface TicketWorkSource {
  work(project: string): Promise<TicketWork[]>;
}

export interface TicketWorktrees extends TicketWorkSource {
  plan(project: string, ticket: Ticket): Promise<TicketPlan>;
  open(project: string, ticket: Ticket, base: string, branch: string): Promise<Worktree>;
}

export interface Browser {
  open(url: string): Promise<void>;
}

export interface AppLifecycle {
  onQuitRequested(listener: () => void): Promise<() => void>;
  quit(): Promise<void>;
}
