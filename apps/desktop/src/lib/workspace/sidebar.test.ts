import { describe, expect, it } from 'vitest';
import { FakeBackend } from '#lib/backend/fake-backend.js';
import { Session } from '#lib/sessions/session.svelte.js';
import { folderLabel, sessionGroups, sessionRows } from './sidebar.js';

const past = (id: string, cwd: string) => ({
  kind: 'past' as const,
  past: { id, cwd, title: null, updatedAt: null }
});

describe('sidebar', () => {
  it('names a folder after its last part and shows the branch of its worktree', () => {
    const worktrees = [
      { path: '/shop/wt/56064', branch: 'fix/iban', main: false },
      { path: '/shop/wt/review', branch: null, main: false }
    ];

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
