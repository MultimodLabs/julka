import type { PullRequest, Ticket, TicketWork } from '#lib/bindings.js';

export type TicketStatus =
  | { kind: 'new' }
  | { kind: 'working'; work: TicketWork }
  | { kind: 'review'; work: TicketWork; pullRequest: PullRequest }
  | { kind: 'paused'; work: TicketWork };

export function ticketStatus(
  ticket: Ticket,
  work: TicketWork[],
  pullRequests: PullRequest[]
): TicketStatus {
  const started = work.find((each) => each.ticket === ticket.number);
  if (!started) return { kind: 'new' };
  const pullRequest = pullRequests.find((each) => each.branch === started.branch);
  if (pullRequest) return { kind: 'review', work: started, pullRequest };
  return started.worktree === null
    ? { kind: 'paused', work: started }
    : { kind: 'working', work: started };
}

export type StatusLabels = { badge: string | null; action: 'Start' | 'Open' | 'Resume' };

export function statusLabels(status: TicketStatus): StatusLabels {
  if (status.kind === 'new') return { badge: null, action: 'Start' };
  const action = status.work.worktree === null ? 'Resume' : 'Open';
  if (status.kind === 'review') return { badge: `PR #${status.pullRequest.number}`, action };
  return { badge: status.kind === 'working' ? 'In progress' : 'Branch only', action };
}
