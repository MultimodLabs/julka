import { describe, expect, it } from 'vitest';
import type { Ticket, TicketLabel } from '#lib/bindings.js';
import type { SessionGroup } from '#lib/workspace/sidebar.js';
import {
  progressLabel,
  readableTitle,
  shownTitle,
  ticketGroups,
  unstarted
} from './ticket-work.js';

const listed = (number: number): Ticket => ({
  number,
  title: `Ticket ${number}`,
  author: 'loic425',
  openedAt: '2026-12-01T08:00:00Z',
  url: `https://github.com/Sylius/Stack/issues/${number}`
});

const group = (folder: string | null, ticket: TicketLabel | null = null): SessionGroup => ({
  folder,
  name: folder ?? 'Stack',
  head: 'main',
  rows: [],
  ticket
});

const label = (number: number): TicketLabel => ({ number, title: `Ticket ${number}` });

describe('ticket work', () => {
  it('keeps the worktrees working on a ticket', () => {
    const started = group('/wt/fix-431', label(431));

    expect(ticketGroups([group(null), group('/wt/rosy-dune'), started])).toEqual([started]);
  });

  it('leaves to start the tickets no worktree works on', () => {
    const groups = [group(null), group('/wt/fix-431', label(431))];

    const listing = { items: [listed(431), listed(450)], failure: 'stale', loading: true };

    expect(unstarted(listing, groups)).toEqual({ ...listing, items: [listed(450)] });
  });

  it('has nothing to start before the tickets are known', () => {
    const listing = { items: null, failure: null, loading: true };

    expect(unstarted(listing, [])).toEqual(listing);
  });

  it('says what a started ticket waits on', () => {
    expect([
      progressLabel('waiting'),
      progressLabel('failed'),
      progressLabel('working'),
      progressLabel(null)
    ]).toEqual(['Needs you', 'Needs you', 'Working', 'Paused']);
  });

  it('moves the bracketed tags of a title to its end', () => {
    expect(readableTitle('[TwigHooks][RFC] A PHP-first DX')).toBe(
      'A PHP-first DX [TwigHooks][RFC]'
    );
  });

  it('keeps a title without tags as it is', () => {
    expect(readableTitle('Fix the cart')).toBe('Fix the cart');
  });

  it('keeps a title made only of tags as it is', () => {
    expect(readableTitle('[RFC]')).toBe('[RFC]');
  });

  it('calls the session started on a ticket after its agent', () => {
    const prompt = 'Work on ticket #441: A PHP-first DX\nhttps://github.com/x';

    expect(shownTitle(prompt, label(441))).toBe('Claude');
  });

  it('keeps the title of a session the user started', () => {
    expect(shownTitle('Add a test', label(441))).toBe('Add a test');
  });

  it('keeps the title of a session outside a ticket', () => {
    expect(shownTitle('Work on ticket #441: x', null)).toBe('Work on ticket #441: x');
  });
});
