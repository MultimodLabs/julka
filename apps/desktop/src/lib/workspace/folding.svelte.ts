import { SvelteMap } from 'svelte/reactivity';
import type { SessionId } from '#lib/bindings.js';
import type { SessionGroup } from './workspace.svelte.js';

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
    this.chosen.set(group.folder ?? '', !this.chosenOrSelected(group, context));
  }

  private chosenOrSelected(group: SessionGroup, context: FoldingContext): boolean {
    return this.chosen.get(group.folder ?? '') ?? holdsSelection(group, context);
  }
}

function holdsSelection(group: SessionGroup, context: FoldingContext): boolean {
  return group.rows.some((row) =>
    row.kind === 'open'
      ? row.session.id === context.selectedSession
      : row.past.id === context.selectedPast
  );
}
