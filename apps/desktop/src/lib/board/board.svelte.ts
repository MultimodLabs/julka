import type { Stage, Task, TaskId } from '#lib/bindings.js';
import type { TaskStore } from '#lib/backend/backend.js';

export type Columns = Record<Stage, Task[]>;

export class Board {
  private tasks = $state<Task[]>([]);
  archived = $state<Task[]>([]);
  failure = $state<string | null>(null);
  readonly columns: Columns = $derived(inColumns(this.tasks));
  private readings = 0;

  constructor(
    private readonly store: TaskStore,
    readonly project: string
  ) {}

  load(): Promise<void> {
    return this.attempt(() => Promise.resolve());
  }

  create(title: string, objective: string): Promise<void> {
    return this.attempt(() => this.store.create(this.project, title, objective));
  }

  edit(task: TaskId, title: string, objective: string): Promise<void> {
    return this.attempt(() => this.store.update(task, title, objective));
  }

  move(task: TaskId, stage: Stage, index: number): Promise<void> {
    const others = this.columns[stage].filter((other) => other.id !== task);
    const above = others[index - 1]?.id ?? null;
    const below = others[index]?.id ?? null;
    return this.attempt(() => this.store.move(task, stage, above, below));
  }

  archive(task: TaskId): Promise<void> {
    return this.attempt(() => this.store.archive(task));
  }

  unarchive(task: TaskId): Promise<void> {
    return this.attempt(() => this.store.unarchive(task));
  }

  private async attempt(write: () => Promise<unknown>): Promise<void> {
    try {
      await write();
      const reading = ++this.readings;
      const [tasks, archived] = await Promise.all([
        this.store.list(this.project),
        this.store.listArchived(this.project)
      ]);
      if (reading !== this.readings) return;
      this.tasks = tasks;
      this.archived = archived;
      this.failure = null;
    } catch (error) {
      this.failure = error instanceof Error ? error.message : String(error);
    }
  }
}

function inColumns(tasks: Task[]): Columns {
  const columns: Columns = { todo: [], in_progress: [], in_review: [], done: [] };
  for (const task of tasks) columns[task.stage].push(task);
  return columns;
}
