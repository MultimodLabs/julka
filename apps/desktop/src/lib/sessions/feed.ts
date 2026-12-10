import type { Entry } from './conversation.js';

export type ToolCall = Extract<Entry, { kind: 'tool' }>;

export type FeedItem =
  { kind: 'entry'; entry: Entry } | { kind: 'work'; id: number; entries: Entry[] };

export type WorkSummary = {
  actions: number;
  failed: number;
  running: boolean;
  asking: boolean;
};

export function feedItems(entries: readonly Entry[], live = false): FeedItem[] {
  const all = turns(entries);
  const folded = live ? all.slice(0, -1) : all;
  const current = live ? (all.at(-1) ?? []) : [];
  return [...folded.flatMap(turnItems), ...current.map(single)];
}

function turns(entries: readonly Entry[]): Entry[][] {
  const found: Entry[][] = [];
  for (const entry of entries) {
    const current = found.at(-1);
    if (entry.kind === 'prompt' || current === undefined) {
      found.push([entry]);
    } else {
      current.push(entry);
    }
  }
  return found;
}

function turnItems(turn: Entry[]): FeedItem[] {
  const first = turn.findIndex(isTool);
  const last = turn.findLastIndex(isTool);
  if (first === -1) return turn.map(single);
  return [
    ...turn.slice(0, first).map(single),
    ...folds(turn.slice(first, last + 1)),
    ...turn.slice(last + 1).map(single)
  ];
}

function folds(work: Entry[]): FeedItem[] {
  const items: FeedItem[] = [];
  for (const entry of work) {
    const last = items.at(-1);
    if (!foldable(entry)) {
      items.push(single(entry));
    } else if (last?.kind === 'work') {
      last.entries.push(entry);
    } else {
      items.push({ kind: 'work', id: entry.id, entries: [entry] });
    }
  }
  return items;
}

function foldable(entry: Entry): boolean {
  return entry.kind === 'tool' || entry.kind === 'text';
}

function single(entry: Entry): FeedItem {
  return { kind: 'entry', entry };
}

function isTool(entry: Entry): entry is ToolCall {
  return entry.kind === 'tool';
}

export function workSummary(entries: readonly Entry[]): WorkSummary {
  const tools = entries.filter(isTool);
  return {
    actions: tools.length,
    failed: tools.filter((tool) => tool.result?.isError === true).length,
    running: tools.some((tool) => tool.result === null),
    asking: entries.some((entry) => permissionPending(entry))
  };
}

function permissionPending(entry: Entry): boolean {
  return (
    (entry.kind === 'tool' || entry.kind === 'permission') && entry.permission?.status === 'pending'
  );
}

export function workLabel(summary: WorkSummary): string {
  const actions = summary.actions === 1 ? '1 action' : `${summary.actions} actions`;
  return summary.failed > 0 ? `${actions} · ${summary.failed} failed` : actions;
}
