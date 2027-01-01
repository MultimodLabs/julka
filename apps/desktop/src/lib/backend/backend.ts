import type {
  ForgeAddress,
  PullRequest,
  Ticket,
  TicketPlan,
  Worktree,
  ProjectHistory,
  Project,
  RunningSession,
  SessionId,
  SessionOrder,
  SessionUpdate,
  Stage,
  Task,
  TaskId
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

export interface TaskStore {
  list(project: string): Promise<Task[]>;
  listArchived(project: string): Promise<Task[]>;
  create(project: string, title: string, objective: string): Promise<Task>;
  importTicket(project: string, ticket: Ticket): Promise<Task>;
  update(task: TaskId, title: string, objective: string): Promise<void>;
  move(task: TaskId, stage: Stage, above: TaskId | null, below: TaskId | null): Promise<void>;
  archive(task: TaskId): Promise<void>;
  unarchive(task: TaskId): Promise<void>;
}

export interface ForgeLocator {
  locate(project: string): Promise<ForgeAddress | null>;
}

export interface ForgeLists {
  tickets(project: string): Promise<Ticket[]>;
  pullRequests(project: string): Promise<PullRequest[]>;
}

export interface TicketWorktrees {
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
