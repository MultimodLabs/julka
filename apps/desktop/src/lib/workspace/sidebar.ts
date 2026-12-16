import type { PastSession, TicketLabel, WorktreeWork } from '#lib/bindings.js';
import type { Session } from '#lib/sessions/session.svelte.js';
import { folderName, samePath } from './paths.js';

export type SessionRow =
  | { kind: 'open'; session: Session }
  | { kind: 'past'; past: PastSession }
  | { kind: 'starting'; start: number; folder: string };

export type SessionGroup = {
  folder: string | null;
  name: string;
  head: string | null;
  rows: SessionRow[];
  ticket: TicketLabel | null;
};

export type StartingRow = Extract<SessionRow, { kind: 'starting' }>;

export function sessionRows(
  starting: StartingRow[],
  opened: Session[],
  past: PastSession[]
): SessionRow[] {
  const fresh = opened.filter((session) => !past.some((earlier) => session.runs(earlier.id)));
  const placed: Session[] = [];
  const listed = past.flatMap((earlier): SessionRow[] => {
    const session = opened.find((running) => running.runs(earlier.id));
    if (session === undefined) return [{ kind: 'past', past: earlier }];
    if (placed.includes(session)) return [];
    placed.push(session);
    return [{ kind: 'open', session }];
  });
  return [
    ...starting,
    ...[...fresh].reverse().map((session): SessionRow => ({ kind: 'open', session })),
    ...listed
  ];
}

export function sessionGroups(
  project: string,
  rows: SessionRow[],
  worktrees: WorktreeWork[]
): SessionGroup[] {
  const group = (folder: string | null, path: string): SessionGroup => ({
    folder,
    ...folderLabel(path, worktrees),
    rows: [],
    ticket: workIn(path, worktrees)?.ticket ?? null
  });
  const own = group(null, project);
  const groups = [
    own,
    ...worktrees
      .filter((work) => !samePath(work.worktree.path, project))
      .map((work) => group(work.worktree.path, work.worktree.path))
  ];
  for (const row of rows) {
    const folder = folderOf(row);
    const found = samePath(folder, project)
      ? own
      : groups.find((candidate) => candidate.folder !== null && samePath(candidate.folder, folder));
    if (found) {
      found.rows.push(row);
    } else {
      groups.push({ ...group(folder, folder), rows: [row] });
    }
  }
  return groups;
}

export function folderLabel(
  folder: string,
  worktrees: WorktreeWork[]
): { name: string; head: string | null } {
  const work = workIn(folder, worktrees);
  const head = work === undefined ? null : (work.worktree.branch ?? 'detached');
  return { name: folderName(folder), head };
}

export function workIn(folder: string, worktrees: WorktreeWork[]): WorktreeWork | undefined {
  return worktrees.find((work) => samePath(work.worktree.path, folder));
}

function folderOf(row: SessionRow): string {
  if (row.kind === 'open') return row.session.workingDir;
  return row.kind === 'past' ? row.past.cwd : row.folder;
}
