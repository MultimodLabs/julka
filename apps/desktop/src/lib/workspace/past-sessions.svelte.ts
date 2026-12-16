import { SvelteMap } from 'svelte/reactivity';
import type { PastSession, Worktree, WorktreeWork } from '#lib/bindings.js';
import type { SessionRegistry } from '#lib/sessions/registry.svelte.js';

export class PastSessions {
  private readonly past = new SvelteMap<string, PastSession[]>();
  private readonly worktrees = new SvelteMap<string, WorktreeWork[]>();
  private readonly failures = new SvelteMap<string, string>();
  private readonly requests = new SvelteMap<string, number>();

  constructor(
    private readonly registry: SessionRegistry,
    private readonly isProject: (path: string) => boolean
  ) {}

  of(path: string): PastSession[] | null {
    return this.past.get(path) ?? null;
  }

  find(path: string, id: string): PastSession | undefined {
    return this.past.get(path)?.find((past) => past.id === id);
  }

  remember(path: string, worktree: Worktree): void {
    const known = this.worktrees.get(path) ?? [];
    if (!known.some((seen) => seen.worktree.path === worktree.path)) {
      this.worktrees.set(path, [...known, { worktree, ticket: null }]);
    }
  }

  worktreesOf(path: string): WorktreeWork[] {
    return this.worktrees.get(path) ?? [];
  }

  hasLoaded(path: string): boolean {
    return this.past.has(path);
  }

  wasAsked(path: string): boolean {
    return this.requests.has(path);
  }

  failureOf(path: string): string | null {
    return this.failures.get(path) ?? null;
  }

  async refresh(path: string): Promise<void> {
    const request = (this.requests.get(path) ?? 0) + 1;
    this.requests.set(path, request);
    const answer = await this.registry.listPast(path).then(
      (history) => history,
      (error: unknown) => ({ failure: error instanceof Error ? error.message : String(error) })
    );
    if (this.requests.get(path) !== request || !this.isProject(path)) return;
    if ('sessions' in answer) {
      this.past.set(path, inKnownOrder(this.past.get(path) ?? [], answer.sessions));
      this.worktrees.set(path, answer.worktrees);
      this.failures.delete(path);
    } else {
      this.failures.set(path, answer.failure);
    }
  }

  forget(path: string): void {
    this.past.delete(path);
    this.worktrees.delete(path);
    this.failures.delete(path);
    this.requests.delete(path);
  }
}

function inKnownOrder(known: PastSession[], listed: PastSession[]): PastSession[] {
  const unknown = listed.filter((past) => !known.some((seen) => seen.id === past.id));
  const kept = known.flatMap((seen) => listed.find((past) => past.id === seen.id) ?? []);
  return [...unknown, ...kept];
}
