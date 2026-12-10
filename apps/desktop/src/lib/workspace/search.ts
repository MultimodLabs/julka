import type { SessionGroup, SessionRow } from './workspace.svelte.js';

export function rowTitle(row: SessionRow): string {
  if (row.kind === 'starting') return 'Starting Claude…';
  return row.kind === 'open' ? row.session.title : (row.past.title ?? 'Untitled session');
}

export function matching(groups: SessionGroup[], query: string): SessionGroup[] {
  const wanted = query.trim().toLowerCase();
  if (wanted === '') return groups;
  const found = (text: string | null) => text?.toLowerCase().includes(wanted) ?? false;
  return groups.flatMap((group) => {
    if (found(group.name) || found(group.head)) return [group];
    const rows = group.rows.filter((row) => row.kind === 'starting' || found(rowTitle(row)));
    return group.folder === null || rows.length > 0 ? [{ ...group, rows }] : [];
  });
}

export function showsSessions(
  groups: SessionGroup[],
  { inView, searching, pending = false }: { inView: boolean; searching: boolean; pending?: boolean }
): boolean {
  return (inView && (!searching || pending)) || groups.some((group) => group.rows.length > 0);
}
