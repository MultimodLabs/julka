import { describe, expect, it } from 'vitest';
import { FakeBackend } from '#lib/backend/fake-backend.js';
import { Session } from '#lib/sessions/session.svelte.js';
import { Folding, ProjectFolding } from './folding.svelte.js';
import type { SessionGroup } from './sidebar.js';

const past = { id: 's-1', cwd: '/shop/wt', title: 'Read the ticket', updatedAt: null };
const session = new Session(7, '/shop/wt', new FakeBackend());
const worktree: SessionGroup = {
  folder: '/shop/wt',
  name: 'wt',
  head: 'feature',
  rows: [
    { kind: 'past', past },
    { kind: 'open', session }
  ],
  ticket: null
};
const nothingSelected = { searching: false, selectedSession: null, selectedPast: null };

describe('worktree folding', () => {
  it('folds a worktree until the user unfolds it', () => {
    const folding = new Folding();

    expect(folding.isUnfolded(worktree, nothingSelected)).toBe(false);
    folding.toggle(worktree, nothingSelected);
    expect(folding.isUnfolded(worktree, nothingSelected)).toBe(true);
    folding.toggle(worktree, nothingSelected);
    expect(folding.isUnfolded(worktree, nothingSelected)).toBe(false);
  });

  it('unfolds every worktree while searching', () => {
    expect(new Folding().isUnfolded(worktree, { ...nothingSelected, searching: true })).toBe(true);
  });

  it('unfolds the worktree holding the session in view', () => {
    const folding = new Folding();

    expect(folding.isUnfolded(worktree, { ...nothingSelected, selectedSession: 7 })).toBe(true);
    expect(folding.isUnfolded(worktree, { ...nothingSelected, selectedPast: 's-1' })).toBe(true);
  });

  it('lets the user fold the worktree in view', () => {
    const folding = new Folding();
    const inView = { ...nothingSelected, selectedSession: 7 };

    folding.toggle(worktree, inView);

    expect(folding.isUnfolded(worktree, inView)).toBe(false);
  });

  it('unfolds a worktree folded by hand when a session starts in it', () => {
    const folding = new Folding();
    folding.toggle(worktree, nothingSelected);
    folding.toggle(worktree, nothingSelected);

    folding.reveal(worktree);

    expect(folding.isUnfolded(worktree, { ...nothingSelected, selectedSession: 7 })).toBe(true);
    expect(folding.isUnfolded(worktree, nothingSelected)).toBe(false);
  });

  it('unfolds a worktree where a session is starting', () => {
    const starting: SessionGroup = {
      ...worktree,
      rows: [{ kind: 'starting', start: 1, folder: '/shop/wt' }]
    };

    expect(new Folding().isUnfolded(starting, nothingSelected)).toBe(true);
  });

  it('remembers the folding of a worktree whatever the spelling of its path', () => {
    const folding = new Folding();
    folding.toggle(worktree, nothingSelected);

    expect(folding.isUnfolded({ ...worktree, folder: '/shop/wt/' }, nothingSelected)).toBe(true);
  });
});

describe('project folding', () => {
  it('folds and unfolds a project', () => {
    const folding = new ProjectFolding();

    folding.toggle('/shop');
    expect(folding.isFolded('/shop')).toBe(true);
    folding.unfold('/shop');

    expect(folding.isFolded('/shop')).toBe(false);
    folding.toggle('/shop');
    folding.toggle('/shop');
    expect(folding.isFolded('/shop')).toBe(false);
  });
});
