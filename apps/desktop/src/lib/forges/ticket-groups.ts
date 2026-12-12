import type { Ticket, TicketWork } from '#lib/bindings.js';
import { folderName, samePath } from '#lib/workspace/paths.js';
import type { SessionGroup, TicketLabel } from '#lib/workspace/sidebar.js';
import { ticketPrompt } from './ticket-launch.svelte.js';

const LEADING_TAGS = /^((?:\[[^\]]*\]\s*)+)(\S.*)$/;

export function withTickets(
  groups: SessionGroup[],
  work: TicketWork[],
  tickets: Ticket[]
): SessionGroup[] {
  const label = (started: TicketWork): TicketLabel => {
    const listed = tickets.find((ticket) => ticket.number === started.ticket);
    return { number: started.ticket, title: started.title ?? listed?.title ?? started.branch };
  };
  const labelled = groups.map((group) => {
    const folder = group.folder;
    if (folder === null) return group;
    const started = work.find((each) => each.worktree !== null && samePath(each.worktree, folder));
    return started === undefined ? group : { ...group, ticket: label(started) };
  });
  const shown = (worktree: string, earlier: TicketWork[]) =>
    groups.some((group) => group.folder !== null && samePath(group.folder, worktree)) ||
    earlier.some((each) => each.worktree !== null && samePath(each.worktree, worktree));
  const unseen = work.flatMap((started, index): SessionGroup[] => {
    const worktree = started.worktree;
    if (worktree === null || shown(worktree, work.slice(0, index))) return [];
    return [
      {
        folder: worktree,
        name: folderName(worktree),
        head: started.branch,
        rows: [],
        ticket: label(started)
      }
    ];
  });
  return [...labelled, ...unseen];
}

export function readableTitle(title: string): string {
  const tagged = LEADING_TAGS.exec(title);
  return tagged === null ? title : `${tagged[2]} ${tagged[1].replace(/\s+/g, '')}`;
}

export function shownTitle(title: string, ticket: TicketLabel | undefined): string {
  return ticket !== undefined && title.startsWith(ticketPrompt(ticket.number)) ? 'Claude' : title;
}
