import type { SessionStatus } from '#lib/sessions/status.js';
import type { SessionGroup } from './sidebar.js';

export type Partition = { active: SessionGroup[]; others: SessionGroup[] };

const URGENCY: Partial<Record<SessionStatus, number>> = {
  failed: 0,
  waiting: 1,
  working: 2,
  starting: 2,
  idle: 3
};
const QUIET = Object.keys(URGENCY).length;

export function liveStatus(group: SessionGroup): SessionStatus | null {
  const live = group.rows
    .flatMap((row) => (row.kind === 'open' ? [row.session.status] : []))
    .filter((status) => URGENCY[status] !== undefined);
  return live.reduce<SessionStatus | null>(
    (most, status) => (most === null || urgency(status) < urgency(most) ? status : most),
    null
  );
}

export function mostUrgent(groups: SessionGroup[]): SessionStatus | null {
  return groups
    .map(liveStatus)
    .reduce<SessionStatus | null>(
      (most, status) => (urgency(status) < urgency(most) ? status : most),
      null
    );
}

export function partitionGroups(
  groups: SessionGroup[],
  inView: (group: SessionGroup) => boolean = () => false
): Partition {
  const isActive = (group: SessionGroup) =>
    (group.folder !== null && group.ticket !== undefined) ||
    liveStatus(group) !== null ||
    inView(group);
  const active = groups
    .filter(isActive)
    .sort((one, other) => urgency(liveStatus(one)) - urgency(liveStatus(other)));
  return { active, others: groups.filter((group) => !isActive(group)) };
}

function urgency(status: SessionStatus | null): number {
  return status === null ? QUIET : (URGENCY[status] ?? QUIET);
}
