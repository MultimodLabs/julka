import { describe, expect, it } from 'vitest';
import { FakeBackend } from '#lib/backend/fake-backend.js';
import { Session } from '#lib/sessions/session.svelte.js';
import { matching, showsSessions } from './search.js';
import type { SessionGroup } from './sidebar.js';

function past(id: string, title: string | null) {
  return { kind: 'past' as const, past: { id, cwd: '/shop', title, updatedAt: null } };
}

const project: SessionGroup = {
  folder: null,
  name: 'shop',
  head: 'release',
  rows: [past('s-1', 'Fix the checkout'), past('s-2', 'Bump deps')],
  ticket: null
};

const worktree: SessionGroup = {
  folder: '/shop/worktrees/56064',
  name: '56064',
  head: 'fix/#56064-iban',
  rows: [past('s-3', 'Read the ticket'), past('s-4', null)],
  ticket: null
};

describe('session search', () => {
  it('keeps starting sessions whatever is searched', () => {
    const starting = { kind: 'starting' as const, start: 1, folder: '/shop' };
    const launching = { ...project, rows: [starting, ...project.rows] };

    expect(matching([launching], 'bump')[0].rows).toEqual([starting, project.rows[1]]);
  });

  it('keeps everything when nothing is searched', () => {
    expect(matching([project, worktree], '  ')).toEqual([project, worktree]);
  });

  it('keeps the sessions whose title matches, whatever the case', () => {
    expect(matching([project, worktree], 'CHECKOUT')).toEqual([
      { ...project, rows: [project.rows[0]] }
    ]);
  });

  it('keeps every session of a worktree whose name or branch matches', () => {
    expect(matching([project, worktree], 'iban')).toEqual([{ ...project, rows: [] }, worktree]);
    expect(matching([project, worktree], '56064')).toEqual([{ ...project, rows: [] }, worktree]);
  });

  it('keeps only the matching sessions of a worktree whose name does not match', () => {
    expect(matching([project, worktree], 'ticket')).toEqual([
      { ...project, rows: [] },
      { ...worktree, rows: [worktree.rows[0]] }
    ]);
  });

  it('drops a worktree without sessions whose name and branch do not match', () => {
    const empty: SessionGroup = { ...worktree, rows: [] };

    expect(matching([project, empty], 'checkout')).toEqual([
      { ...project, rows: [project.rows[0]] }
    ]);
  });

  it('keeps every session of the project folder when its branch matches', () => {
    expect(matching([project, worktree], 'release')).toEqual([project]);
  });

  it('finds an untitled session by the name it is shown with', () => {
    expect(matching([worktree], 'untitled')).toEqual([{ ...worktree, rows: [worktree.rows[1]] }]);
  });

  it('finds an open session by its title', () => {
    const session = new Session(1, '/shop', new FakeBackend());
    const open: SessionGroup = { ...project, rows: [{ kind: 'open', session }] };

    expect(matching([open], 'new session')).toEqual([open]);
  });

  it('shows the sessions of a project that has some, or of the project in view', () => {
    const empty = { ...project, rows: [] };

    expect(showsSessions([project], { inView: false, searching: false })).toBe(true);
    expect(showsSessions([empty], { inView: false, searching: false })).toBe(false);
    expect(showsSessions([empty], { inView: true, searching: false })).toBe(true);
    expect(showsSessions([empty], { inView: true, searching: true })).toBe(false);
    expect(showsSessions([empty], { inView: true, searching: true, pending: true })).toBe(true);
  });
});
