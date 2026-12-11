import type {
  ForgeAddress,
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
}

export interface ForgeLocator {
  locate(project: string): Promise<ForgeAddress | null>;
}

export interface AppLifecycle {
  onQuitRequested(listener: () => void): Promise<() => void>;
  quit(): Promise<void>;
}
