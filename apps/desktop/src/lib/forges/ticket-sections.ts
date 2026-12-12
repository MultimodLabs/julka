import type { Ticket, TicketWork } from '#lib/bindings.js';
import type { SessionStatus } from '#lib/sessions/status.js';
import type { SessionGroup } from '#lib/workspace/sidebar.js';
import { liveStatus } from '#lib/workspace/activity.js';
import { samePath } from '#lib/workspace/paths.js';
import type { TicketStatus } from './ticket-status.js';

export const TO_START_PREVIEW = 5;

export type StartedTicket = { ticket: Ticket; status: TicketStatus };
export type TicketSections = { started: StartedTicket[]; toStart: Ticket[] };

export function ticketSections(
  tickets: Ticket[],
  statusOf: (ticket: Ticket) => TicketStatus
): TicketSections {
  const started: StartedTicket[] = [];
  const toStart: Ticket[] = [];
  for (const ticket of tickets) {
    const status = statusOf(ticket);
    if (status.kind === 'new') {
      toStart.push(ticket);
    } else {
      started.push({ ticket, status });
    }
  }
  return { started, toStart };
}

export function liveOfWork(groups: SessionGroup[], work: TicketWork): SessionStatus | null {
  const worktree = work.worktree;
  if (worktree === null) return null;
  const group = groups.find((each) => each.folder !== null && samePath(each.folder, worktree));
  return group === undefined ? null : liveStatus(group);
}

export function progressLabel(live: SessionStatus | null): string {
  if (live === 'waiting' || live === 'failed') return 'Needs you';
  return live === 'working' || live === 'starting' ? 'Working' : 'Paused';
}
