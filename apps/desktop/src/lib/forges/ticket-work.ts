import type { Ticket, TicketLabel } from '#lib/bindings.js';
import type { SessionStatus } from '#lib/sessions/status.js';
import type { SessionGroup } from '#lib/workspace/sidebar.js';
import type { Listing } from './project-lists.svelte.js';
import { ticketPrompt } from './ticket-launch.svelte.js';

const LEADING_TAGS = /^((?:\[[^\]]*\]\s*)+)(\S.*)$/;

export type TicketGroup = SessionGroup & { folder: string; ticket: TicketLabel };

export function ticketGroups(groups: SessionGroup[]): TicketGroup[] {
  return groups.filter(
    (group): group is TicketGroup => group.folder !== null && group.ticket !== null
  );
}

export function unstarted(tickets: Listing<Ticket>, groups: SessionGroup[]): Listing<Ticket> {
  const started = new Set(ticketGroups(groups).map((group) => group.ticket.number));
  const items = tickets.items?.filter((ticket) => !started.has(ticket.number)) ?? null;
  return { ...tickets, items };
}

export function progressLabel(live: SessionStatus | null): string {
  if (live === 'waiting' || live === 'failed') return 'Needs you';
  return live === 'working' || live === 'starting' ? 'Working' : 'Paused';
}

export function readableTitle(title: string): string {
  const tagged = LEADING_TAGS.exec(title);
  return tagged === null ? title : `${tagged[2]} ${tagged[1].replace(/\s+/g, '')}`;
}

export function shownTitle(title: string, ticket: TicketLabel | null): string {
  return ticket !== null && title.startsWith(ticketPrompt(ticket.number)) ? 'Claude' : title;
}
