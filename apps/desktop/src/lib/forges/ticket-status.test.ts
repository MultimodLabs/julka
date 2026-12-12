import { describe, expect, it } from 'vitest';
import type { PullRequest, Ticket, TicketWork } from '#lib/bindings.js';
import { statusLabels, ticketStatus } from './ticket-status.js';

const ticket: Ticket = {
  number: 450,
  title: 'Add cacheable Twig hooks',
  author: 'johnkrovitch',
  openedAt: '2026-12-10T08:00:00Z',
  url: 'https://github.com/Sylius/Stack/issues/450'
};

const inWorktree: TicketWork = {
  ticket: 450,
  branch: 'fix/#450-hooks',
  title: 'Add cacheable Twig hooks',
  worktree: '/code/worktrees/stack/fix-450-hooks'
};

const pullRequest: PullRequest = {
  number: 460,
  title: 'Cacheable Twig hooks',
  author: 'loic425',
  openedAt: '2026-12-11T08:00:00Z',
  url: 'https://github.com/Sylius/Stack/pull/460',
  branch: 'fix/#450-hooks'
};

describe('ticket status', () => {
  it('is new while nothing was started for the ticket', () => {
    expect(ticketStatus(ticket, [], [])).toEqual({ kind: 'new' });
  });

  it('ignores the work of other tickets', () => {
    expect(ticketStatus(ticket, [{ ...inWorktree, ticket: 12 }], [])).toEqual({ kind: 'new' });
  });

  it('is in progress while its worktree exists', () => {
    expect(ticketStatus(ticket, [inWorktree], [])).toEqual({ kind: 'working', work: inWorktree });
  });

  it('is in review once a pull request comes from its branch', () => {
    expect(ticketStatus(ticket, [inWorktree], [pullRequest])).toEqual({
      kind: 'review',
      work: inWorktree,
      pullRequest
    });
  });

  it('ignores pull requests from other branches', () => {
    expect(
      ticketStatus(ticket, [inWorktree], [{ ...pullRequest, branch: 'fix/#12-typo' }])
    ).toEqual({ kind: 'working', work: inWorktree });
  });

  it('is paused when only its branch is left', () => {
    const branchOnly = { ...inWorktree, worktree: null };

    expect(ticketStatus(ticket, [branchOnly], [])).toEqual({ kind: 'paused', work: branchOnly });
  });
});

describe('ticket status labels', () => {
  it('offers to start a new ticket', () => {
    expect(statusLabels({ kind: 'new' })).toEqual({ badge: null, action: 'Start' });
  });

  it('offers to open a ticket in progress', () => {
    expect(statusLabels({ kind: 'working', work: inWorktree })).toEqual({
      badge: 'In progress',
      action: 'Open'
    });
  });

  it('names the pull request of a ticket in review', () => {
    expect(statusLabels({ kind: 'review', work: inWorktree, pullRequest })).toEqual({
      badge: 'PR #460',
      action: 'Open'
    });
  });

  it('offers to resume a ticket in review whose worktree is gone', () => {
    const branchOnly = { ...inWorktree, worktree: null };

    expect(statusLabels({ kind: 'review', work: branchOnly, pullRequest }).action).toBe('Resume');
  });

  it('offers to resume a paused ticket', () => {
    expect(statusLabels({ kind: 'paused', work: { ...inWorktree, worktree: null } })).toEqual({
      badge: 'Branch only',
      action: 'Resume'
    });
  });
});
