import { homeDir } from '@tauri-apps/api/path';
import { open } from '@tauri-apps/plugin-dialog';
import { openUrl } from '@tauri-apps/plugin-opener';
import { commands, events } from '#lib/bindings.js';
import type {
  AppLifecycle,
  Backend,
  Browser,
  Folders,
  ForgeLists,
  ForgeLocator,
  ProjectStore,
  TaskStore,
  TicketWorktrees
} from './backend.js';

export const tauriBackend: Backend = {
  async startSession(session, project, workingDir, resume) {
    await asError(commands.startSession(session, project, workingDir, resume));
  },
  runningSessions() {
    return asError(commands.runningSessions());
  },
  listSessions(workingDir) {
    return asError(commands.listSessions(workingDir));
  },
  async orderSession(session, order) {
    await asError(commands.orderSession(session, order));
  },
  onSessionUpdates(listener) {
    return events.sessionsUpdated.listen(({ payload }) => listener(payload));
  }
};

export const tauriProjects: ProjectStore = {
  list() {
    return asError(commands.listProjects());
  },
  add(path) {
    return asError(commands.addProject(path));
  },
  async remove(path) {
    await asError(commands.removeProject(path));
  },
  async removeWorktree(project, folder) {
    await asError(commands.removeWorktree(project, folder));
  }
};

export const tauriTasks: TaskStore = {
  list(project) {
    return asError(commands.listTasks(project));
  },
  listArchived(project) {
    return asError(commands.listArchivedTasks(project));
  },
  create(project, title, objective) {
    return asError(commands.createTask(project, title, objective));
  },
  importTicket(project, ticket) {
    return asError(commands.importTicket(project, ticket));
  },
  async update(task, title, objective) {
    await asError(commands.updateTask(task, title, objective));
  },
  async move(task, stage, above, below) {
    await asError(commands.moveTask(task, stage, above, below));
  },
  async archive(task) {
    await asError(commands.archiveTask(task));
  },
  async unarchive(task) {
    await asError(commands.unarchiveTask(task));
  }
};

export const tauriForges: ForgeLocator = {
  locate(project) {
    return asError(commands.projectForge(project));
  }
};

export const tauriForgeLists: ForgeLists = {
  tickets(project) {
    return asError(commands.forgeTickets(project));
  },
  pullRequests(project) {
    return asError(commands.forgePullRequests(project));
  }
};

export const tauriTicketWorktrees: TicketWorktrees = {
  plan(project, ticket) {
    return asError(commands.planTicket(project, ticket.number, ticket.title));
  },
  open(project, ticket, base, branch) {
    return asError(commands.openTicket(project, ticket.number, ticket.title, base, branch));
  }
};

export const tauriBrowser: Browser = {
  open(url) {
    return openUrl(url);
  }
};

export const tauriLifecycle: AppLifecycle = {
  onQuitRequested(listener) {
    return events.quitRequested.listen(() => listener());
  },
  async quit() {
    await asError(commands.quit());
  }
};

async function asError<T>(invocation: Promise<T>): Promise<T> {
  try {
    return await invocation;
  } catch (error) {
    throw error instanceof Error ? error : new Error(String(error));
  }
}

export const tauriFolders: Folders = {
  async pick() {
    const picked = await open({ directory: true });
    return typeof picked === 'string' ? picked : null;
  },
  home() {
    return homeDir();
  }
};
