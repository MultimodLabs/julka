import type { Stage, Task, TaskId, Ticket } from '#lib/bindings.js';
import type { TaskStore } from '#lib/backend/backend.js';

export type Columns = Record<Stage, Task[]>;

export class Board {
  private tasks = $state<Task[]>([]);
  archived = $state<Task[]>([]);
  failure = $state<string | null>(null);
  loaded = $state(false);
  showingArchive = $state(false);
  spotlight = $state<TaskId | null>(null);
  readonly columns: Columns = $derived(inColumns(this.tasks));
  readonly empty: boolean = $derived(this.loaded && this.tasks.length === 0);
  private readings = 0;

  constructor(
    private readonly store: TaskStore,
    readonly project: string
  ) {}

  async load(): Promise<void> {
    await this.attempt(() => Promise.resolve());
  }

  create(title: string, objective: string): Promise<boolean> {
    return this.withTitle(title, () =>
      this.store.create(this.project, title.trim(), objective.trim())
    );
  }

  async importTicket(ticket: Ticket): Promise<boolean> {
    const imported = this.store.importTicket(this.project, ticket);
    const done = await this.attempt(() => imported);
    if (done) this.pointAt(await imported);
    return done;
  }

  edit(task: TaskId, title: string, objective: string): Promise<boolean> {
    return this.withTitle(title, () => this.store.update(task, title.trim(), objective.trim()));
  }

  async move(task: TaskId, stage: Stage, index: number): Promise<void> {
    const others = this.columns[stage].filter((other) => other.id !== task);
    const above = others[index - 1]?.id ?? null;
    const below = others[index]?.id ?? null;
    await this.attempt(() => this.store.move(task, stage, above, below));
  }

  sendTo(task: TaskId, stage: Stage): Promise<void> {
    const others = this.columns[stage].filter((other) => other.id !== task);
    return this.move(task, stage, others.length);
  }

  canMoveUp(task: TaskId): boolean {
    return this.placeOf(task).index > 0;
  }

  canMoveDown(task: TaskId): boolean {
    const { stage, index } = this.placeOf(task);
    return index < this.columns[stage].length - 1;
  }

  moveUp(task: TaskId): Promise<void> {
    const { stage, index } = this.placeOf(task);
    return this.move(task, stage, index - 1);
  }

  moveDown(task: TaskId): Promise<void> {
    const { stage, index } = this.placeOf(task);
    return this.move(task, stage, index + 1);
  }

  async archive(task: TaskId): Promise<void> {
    await this.attempt(() => this.store.archive(task));
  }

  async unarchive(task: TaskId): Promise<void> {
    await this.attempt(() => this.store.unarchive(task));
  }

  private pointAt(task: Task): void {
    this.showingArchive = task.archived;
    this.spotlight = task.id;
  }

  private placeOf(task: TaskId): { stage: Stage; index: number } {
    const stage = this.tasks.find((shown) => shown.id === task)?.stage ?? 'todo';
    return { stage, index: this.columns[stage].findIndex((shown) => shown.id === task) };
  }

  private withTitle(title: string, write: () => Promise<unknown>): Promise<boolean> {
    return title.trim() === '' ? Promise.resolve(false) : this.attempt(write);
  }

  private async attempt(write: () => Promise<unknown>): Promise<boolean> {
    this.spotlight = null;
    try {
      await write();
      const reading = ++this.readings;
      const [tasks, archived] = await Promise.all([
        this.store.list(this.project),
        this.store.listArchived(this.project)
      ]);
      if (reading === this.readings) {
        this.tasks = tasks;
        this.archived = archived;
        this.failure = null;
        this.loaded = true;
      }
      return true;
    } catch (error) {
      this.failure = error instanceof Error ? error.message : String(error);
      return false;
    }
  }
}

function inColumns(tasks: Task[]): Columns {
  const columns: Columns = { todo: [], in_progress: [], in_review: [], done: [] };
  for (const task of tasks) columns[task.stage].push(task);
  return columns;
}
