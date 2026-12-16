import { describe, expect, it } from 'vitest';
import { FakeBackend } from '#lib/backend/fake-backend.js';
import { Session } from '#lib/sessions/session.svelte.js';
import type { TicketLabel } from '#lib/bindings.js';
import { folderLabel, sessionGroups, sessionRows } from './sidebar.js';

const work = (path: string, branch: string | null, ticket: TicketLabel | null = null) => ({
  worktree: { path, branch, main: false },
  ticket
});

const past = (id: string, cwd: string) => ({
  kind: 'past' as const,
  past: { id, cwd, title: null, updatedAt: null }
});

describe('sidebar', () => {
  it('names a folder after its last part and shows the branch of its worktree', () => {
    const worktrees = [work('/shop/wt/56064', 'fix/iban'), work('/shop/wt/review', null)];

    expect(folderLabel('/shop/wt/56064/', worktrees)).toEqual({ name: '56064', head: 'fix/iban' });
    expect(folderLabel('/shop/wt/review', worktrees)).toEqual({ name: 'review', head: 'detached' });
    expect(folderLabel('/shop/elsewhere', worktrees)).toEqual({ name: 'elsewhere', head: null });
  });

  it('keeps the project group first and gathers the other rows by folder', () => {
    const groups = sessionGroups(
      '/shop',
      [past('a', '/shop/wt/1'), past('b', '/shop'), past('c', '/shop/wt/1')],
      []
    );

    expect(groups.map((found) => [found.folder, found.rows.length])).toEqual([
      [null, 1],
      ['/shop/wt/1', 2]
    ]);
  });

  it('lists every worktree, even one without a session', () => {
    const groups = sessionGroups(
      '/shop',
      [past('a', '/shop/wt/1')],
      [work('/shop', 'main'), work('/shop/wt/1', 'fix/one'), work('/shop/wt/2', 'fix/two')]
    );

    expect(groups.map((found) => [found.folder, found.head, found.rows.length])).toEqual([
      [null, 'main', 0],
      ['/shop/wt/1', 'fix/one', 1],
      ['/shop/wt/2', 'fix/two', 0]
    ]);
  });

  it('gives each worktree the ticket it works on', () => {
    const ticket = { number: 431, title: 'Lower the entry barrier' };
    const groups = sessionGroups(
      '/shop',
      [],
      [work('/shop', 'main'), work('/shop/wt/431', 'fix/#431', ticket)]
    );

    expect(groups.map((found) => found.ticket)).toEqual([null, ticket]);
  });

  it('keeps the project folder as the project group when it works on a ticket', () => {
    const ticket = { number: 12, title: null };
    const groups = sessionGroups('/shop', [], [work('/shop', 'fix/#12-typo', ticket)]);

    expect(groups.map((found) => [found.folder, found.head, found.ticket])).toEqual([
      [null, 'fix/#12-typo', ticket]
    ]);
  });

  it('lists the starting rows, then new sessions newest first, then the past in its order', () => {
    const backend = new FakeBackend();
    const older = new Session(1, '/shop', backend);
    const newer = new Session(2, '/shop', backend);
    const resumed = new Session(3, '/shop', backend, {
      id: 's-2',
      cwd: '/shop',
      title: 'Fix the build',
      updatedAt: null
    });
    const starting = { kind: 'starting' as const, start: 1, folder: '/shop' };

    const rows = sessionRows(
      [starting],
      [older, resumed, newer],
      [past('s-1', '/shop').past, past('s-2', '/shop').past]
    );

    expect(rows).toEqual([
      starting,
      { kind: 'open', session: newer },
      { kind: 'open', session: older },
      past('s-1', '/shop'),
      { kind: 'open', session: resumed }
    ]);
  });
});
