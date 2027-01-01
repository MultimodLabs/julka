import type { Stage, Task, TaskId, Ticket, TicketLink } from '#lib/bindings.js';
import type { TaskStore } from './backend.js';

type Stored = { project: string; task: Task };

export class FakeTaskStore implements TaskStore {
  failure: string | null = null;
  private readonly projects: string[];
  private stored: Stored[] = [];
  private lastId = 0;
  private held: Promise<void> | null = null;

  constructor(projects: string[]) {
    this.projects = projects.map(normalized);
  }

  holdList(): () => void {
    let release: () => void = () => {};
    this.held = new Promise((resolve) => {
      release = resolve;
    });
    return () => release();
  }

  list(project: string): Promise<Task[]> {
    const held = this.held;
    this.held = null;
    const answer = this.settle(() => this.of(project, false));
    return held === null ? answer : answer.then((tasks) => held.then(() => tasks));
  }

  listArchived(project: string): Promise<Task[]> {
    return this.settle(() => this.of(project, true));
  }

  create(project: string, title: string, objective: string): Promise<Task> {
    return this.settle(() => this.add(project, title, objective, null));
  }

  importTicket(project: string, ticket: Ticket): Promise<Task> {
    return this.settle(() => {
      const path = normalized(project);
      const existing = this.stored.find(
        (stored) => stored.project === path && stored.task.ticket?.number === ticket.number
      );
      if (existing !== undefined) return { ...existing.task };
      const link = { number: ticket.number, url: ticket.url };
      return this.add(project, ticket.title, ticket.body, link);
    });
  }

  update(task: TaskId, title: string, objective: string): Promise<void> {
    return this.settle(() => {
      Object.assign(this.find(task).task, { title, objective });
    });
  }

  move(task: TaskId, stage: Stage, above: TaskId | null, below: TaskId | null): Promise<void> {
    return this.settle(() => {
      const moved = this.find(task);
      const aboveIndex = this.neighbourIndex(moved, stage, above);
      const belowIndex = this.neighbourIndex(moved, stage, below);
      if (aboveIndex !== null && belowIndex !== null && aboveIndex >= belowIndex) {
        throw new Error('the task above must come before the task below');
      }
      this.stored = this.stored.filter((stored) => stored !== moved);
      moved.task.stage = stage;
      this.stored.splice(this.placeFor(above, below), 0, moved);
    });
  }

  archive(task: TaskId): Promise<void> {
    return this.settle(() => {
      this.find(task).task.archived = true;
    });
  }

  unarchive(task: TaskId): Promise<void> {
    return this.settle(() => {
      const unarchived = this.find(task);
      unarchived.task.archived = false;
      this.stored = [...this.stored.filter((stored) => stored !== unarchived), unarchived];
    });
  }

  private add(project: string, title: string, objective: string, ticket: TicketLink | null): Task {
    const path = normalized(project);
    if (!this.projects.includes(path)) throw new Error(`${path} is not a Julka project`);
    this.lastId += 1;
    const task: Task = {
      id: this.lastId,
      title,
      objective,
      stage: 'todo',
      archived: false,
      ticket
    };
    this.stored.push({ project: path, task });
    return { ...task };
  }

  private neighbourIndex(moved: Stored, stage: Stage, neighbour: TaskId | null): number | null {
    if (neighbour === null) return null;
    const index = this.stored.findIndex(
      (stored) =>
        stored !== moved &&
        stored.task.id === neighbour &&
        stored.project === moved.project &&
        stored.task.stage === stage &&
        !stored.task.archived
    );
    if (index === -1) throw new Error(`task ${neighbour} is not in that column`);
    return index;
  }

  private of(project: string, archived: boolean): Task[] {
    const path = normalized(project);
    return this.stored
      .filter((stored) => stored.project === path && stored.task.archived === archived)
      .map((stored) => ({ ...stored.task }));
  }

  private placeFor(above: TaskId | null, below: TaskId | null): number {
    if (above !== null) return this.indexOf(above) + 1;
    if (below !== null) return this.indexOf(below);
    return this.stored.length;
  }

  private find(task: TaskId): Stored {
    return this.stored[this.indexOf(task)];
  }

  private indexOf(task: TaskId): number {
    const index = this.stored.findIndex((stored) => stored.task.id === task);
    if (index === -1) throw new Error(`task ${task} no longer exists`);
    return index;
  }

  private settle<T>(action: () => T): Promise<T> {
    if (this.failure !== null) return Promise.reject(new Error(this.failure));
    try {
      return Promise.resolve(action());
    } catch (error) {
      return Promise.reject(error instanceof Error ? error : new Error(String(error)));
    }
  }
}

function normalized(path: string): string {
  return path.replace(/[/\\]+$/, '') || path;
}
