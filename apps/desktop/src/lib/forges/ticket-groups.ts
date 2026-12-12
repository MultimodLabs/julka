import type { Ticket, TicketWork } from '#lib/bindings.js';
import { samePath } from '#lib/workspace/paths.js';
import type { SessionGroup, TicketLabel } from '#lib/workspace/sidebar.js';
import { ticketPrompt } from './ticket-launch.svelte.js';

const LEADING_TAGS = /^((?:\[[^\]]*\]\s*)+)(\S.*)$/;

export function withTickets(
  groups: SessionGroup[],
  work: TicketWork[],
  tickets: Ticket[]
): SessionGroup[] {
  return groups.map((group) => {
    const folder = group.folder;
    if (folder === null) return group;
    const started = work.find((each) => each.worktree !== null && samePath(each.worktree, folder));
    if (started === undefined) return group;
    const listed = tickets.find((ticket) => ticket.number === started.ticket);
    const title = started.title ?? listed?.title ?? started.branch;
    return { ...group, ticket: { number: started.ticket, title } };
  });
}

export function readableTitle(title: string): string {
  const tagged = LEADING_TAGS.exec(title);
  return tagged === null ? title : `${tagged[2]} ${tagged[1].replace(/\s+/g, '')}`;
}

export function shownTitle(title: string, ticket: TicketLabel | undefined): string {
  return ticket !== undefined && title.startsWith(ticketPrompt(ticket.number)) ? 'Claude' : title;
}
