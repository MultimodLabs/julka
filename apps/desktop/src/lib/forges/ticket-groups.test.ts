import { describe, expect, it } from 'vitest';
import type { TicketWork } from '#lib/bindings.js';
import type { SessionGroup } from '#lib/workspace/sidebar.js';
import { readableTitle, shownTitle, withTickets } from './ticket-groups.js';

const folder = '/code/worktrees/stack/fix-441-dx';

const group = (path: string | null): SessionGroup => ({
  folder: path,
  name: 'fix-441-dx',
  head: 'fix/#441-dx',
  rows: []
});

const work = (title: string | null): TicketWork => ({
  ticket: 441,
  branch: 'fix/#441-dx',
  title,
  worktree: folder
});

const listed = {
  number: 441,
  title: 'A PHP-first DX',
  author: 'loic425',
  openedAt: '2026-12-07T08:00:00Z',
  url: 'https://github.com/Sylius/Stack/issues/441'
};

describe('ticket groups', () => {
  it('names the worktree of a ticket after the ticket', () => {
    expect(withTickets([group(folder)], [work('A PHP-first DX')], [])[0].ticket).toEqual({
      number: 441,
      title: 'A PHP-first DX'
    });
  });

  it('takes the title from the ticket list when none was kept', () => {
    expect(withTickets([group(folder)], [work(null)], [listed])[0].ticket?.title).toBe(
      'A PHP-first DX'
    );
  });

  it('falls back on the branch when the title is unknown', () => {
    expect(withTickets([group(folder)], [work(null)], [])[0].ticket?.title).toBe('fix/#441-dx');
  });

  it('leaves the project folder and other worktrees alone', () => {
    const others = [group(null), group('/code/worktrees/stack/stack-48')];

    expect(
      withTickets(others, [work('A PHP-first DX')], [])
        .slice(0, 2)
        .map((each) => each.ticket)
    ).toEqual([undefined, undefined]);
  });

  it('lists the worktree of a started ticket even before its sessions are known', () => {
    expect(withTickets([group(null)], [work('A PHP-first DX')], [])).toEqual([
      group(null),
      {
        folder,
        name: 'fix-441-dx',
        head: 'fix/#441-dx',
        rows: [],
        ticket: { number: 441, title: 'A PHP-first DX' }
      }
    ]);
  });

  it('lists a worktree shared by two tickets once', () => {
    const twice = [work('First'), { ...work('Second'), ticket: 442 }];

    expect(withTickets([], twice, []).map((each) => each.folder)).toEqual([folder]);
  });

  it('lists no worktree for a ticket left without one', () => {
    expect(withTickets([group(null)], [{ ...work('A PHP-first DX'), worktree: null }], [])).toEqual(
      [group(null)]
    );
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

    expect(shownTitle(prompt, { number: 441, title: 'A PHP-first DX' })).toBe('Claude');
  });

  it('keeps the title of a session the user started', () => {
    expect(shownTitle('Add a test', { number: 441, title: 'A PHP-first DX' })).toBe('Add a test');
  });

  it('keeps the title of a session outside a ticket', () => {
    expect(shownTitle('Work on ticket #441: x', undefined)).toBe('Work on ticket #441: x');
  });
});
