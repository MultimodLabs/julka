import { SvelteMap, SvelteSet } from 'svelte/reactivity';
import type { SessionId } from '#lib/bindings.js';
import { normalized } from './paths.js';
import type { SessionGroup } from './sidebar.js';

export type FoldingContext = {
  searching: boolean;
  selectedSession: SessionId | null;
  selectedPast: string | null;
};

export class Folding {
  private readonly chosen = new SvelteMap<string, boolean>();

  isUnfolded(group: SessionGroup, context: FoldingContext): boolean {
    return context.searching || this.chosenOrSelected(group, context);
  }

  toggle(group: SessionGroup, context: FoldingContext): void {
    this.chosen.set(keyOf(group), !this.chosenOrSelected(group, context));
  }

  reveal(group: SessionGroup): void {
    this.chosen.delete(keyOf(group));
  }

  private chosenOrSelected(group: SessionGroup, context: FoldingContext): boolean {
    return this.chosen.get(keyOf(group)) ?? holdsSelection(group, context);
  }
}

function keyOf(group: SessionGroup): string {
  return normalized(group.folder ?? '');
}

export function holdsSelection(group: SessionGroup, context: FoldingContext): boolean {
  return group.rows.some((row) => {
    if (row.kind === 'starting') return true;
    return row.kind === 'open'
      ? row.session.id === context.selectedSession
      : row.past.id === context.selectedPast;
  });
}

export class ProjectFolding {
  private readonly folded = new SvelteSet<string>();

  toggle(path: string): void {
    if (!this.folded.delete(path)) {
      this.folded.add(path);
    }
  }

  unfold(path: string): void {
    this.folded.delete(path);
  }

  isFolded(path: string): boolean {
    return this.folded.has(path);
  }
}
