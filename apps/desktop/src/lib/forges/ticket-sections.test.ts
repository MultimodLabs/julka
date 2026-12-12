import { describe, expect, it } from 'vitest';
import type { Ticket, TicketWork } from '#lib/bindings.js';
import type { Session } from '#lib/sessions/session.svelte.js';
import type { SessionGroup } from '#lib/workspace/sidebar.js';
import { liveOfWork, progressLabel, ticketSections } from './ticket-sections.js';
import type { TicketStatus } from './ticket-status.js';

const ticket = (number: number): Ticket => ({
  number,
  title: `Ticket ${number}`,
  author: 'loic425',
  openedAt: '2026-12-01T08:00:00Z',
  url: `https://github.com/Sylius/Stack/issues/${number}`
});

const work: TicketWork = {
  ticket: 431,
  branch: 'fix/#431-x',
  title: 'Ticket 431',
  worktree: '/code/worktrees/stack/fix-431-x'
};

describe('ticket sections', () => {
  it('puts the started tickets apart from those to start, keeping their order', () => {
    const statusOf = (each: Ticket): TicketStatus =>
      each.number === 431 ? { kind: 'working', work } : { kind: 'new' };

    expect(ticketSections([ticket(450), ticket(431), ticket(12)], statusOf)).toEqual({
      started: [{ ticket: ticket(431), status: { kind: 'working', work } }],
      toStart: [ticket(450), ticket(12)]
    });
  });

  it('finds the live status of a ticket in the sidebar groups', () => {
    const groups: SessionGroup[] = [
      {
        folder: '/code/worktrees/stack/fix-431-x/',
        name: 'fix-431-x',
        head: 'fix/#431-x',
        rows: [{ kind: 'open', session: { status: 'waiting' } as Session }]
      }
    ];

    expect(liveOfWork(groups, work)).toBe('waiting');
  });

  it('finds no live status for a ticket without a worktree', () => {
    expect(liveOfWork([], { ...work, worktree: null })).toBeNull();
  });

  it('says what a started ticket waits on', () => {
    expect([
      progressLabel('waiting'),
      progressLabel('failed'),
      progressLabel('working'),
      progressLabel(null)
    ]).toEqual(['Needs you', 'Needs you', 'Working', 'Paused']);
  });
});
