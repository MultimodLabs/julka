import type { PastSession, Worktree } from '#lib/bindings.js';
import type { Session } from '#lib/sessions/session.svelte.js';
import { folderName, samePath } from './paths.js';

export type SessionRow =
  | { kind: 'open'; session: Session }
  | { kind: 'past'; past: PastSession }
  | { kind: 'starting'; start: number; folder: string };

export type TicketLabel = { number: number; title: string };

export type SessionGroup = {
  folder: string | null;
  name: string;
  head: string | null;
  rows: SessionRow[];
  ticket?: TicketLabel;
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
  worktrees: Worktree[]
): SessionGroup[] {
  const own: SessionGroup = { folder: null, ...folderLabel(project, worktrees), rows: [] };
  const groups = [own];
  for (const row of rows) {
    const folder = folderOf(row);
    const group = samePath(folder, project)
      ? own
      : groups.find((candidate) => candidate.folder !== null && samePath(candidate.folder, folder));
    if (group) {
      group.rows.push(row);
    } else {
      groups.push({ folder, ...folderLabel(folder, worktrees), rows: [row] });
    }
  }
  return groups;
}

export function folderLabel(
  folder: string,
  worktrees: Worktree[]
): { name: string; head: string | null } {
  const worktree = worktrees.find((candidate) => samePath(candidate.path, folder));
  const head = worktree === undefined ? null : (worktree.branch ?? 'detached');
  return { name: folderName(folder), head };
}

function folderOf(row: SessionRow): string {
  if (row.kind === 'open') return row.session.workingDir;
  return row.kind === 'past' ? row.past.cwd : row.folder;
}
