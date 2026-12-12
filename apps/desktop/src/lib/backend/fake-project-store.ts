import type { Project } from '#lib/bindings.js';
import type { ProjectStore } from './backend.js';

export class FakeProjectStore implements ProjectStore {
  saved: Project[] = [];
  failure: string | null = null;
  removedWorktrees: { project: string; folder: string }[] = [];
  worktreeRefusal: string | null = null;

  list(): Promise<Project[]> {
    return this.settle(() => [...this.saved]);
  }

  add(path: string): Promise<Project> {
    return this.settle(() => {
      const project = { path, name: path.split('/').filter(Boolean).pop() ?? path };
      if (!this.saved.some((saved) => saved.path === path)) {
        this.saved.push(project);
      }
      return project;
    });
  }

  remove(path: string): Promise<void> {
    return this.settle(() => {
      this.saved = this.saved.filter((saved) => saved.path !== path);
    });
  }

  removeWorktree(project: string, folder: string): Promise<void> {
    if (this.worktreeRefusal !== null) return Promise.reject(new Error(this.worktreeRefusal));
    this.removedWorktrees.push({ project, folder });
    return Promise.resolve();
  }

  private settle<T>(action: () => T): Promise<T> {
    return this.failure === null
      ? Promise.resolve(action())
      : Promise.reject(new Error(this.failure));
  }
}
