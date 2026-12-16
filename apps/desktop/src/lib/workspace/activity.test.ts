import { describe, expect, it } from 'vitest';
import type { Session } from '#lib/sessions/session.svelte.js';
import type { SessionStatus } from '#lib/sessions/status.js';
import type { SessionGroup, SessionRow } from './sidebar.js';
import { liveStatus, mostUrgent, partitionGroups } from './activity.js';

const open = (status: SessionStatus): SessionRow => ({
  kind: 'open',
  session: { status } as Session
});

const past: SessionRow = {
  kind: 'past',
  past: { id: 's-1', cwd: '/w', title: 'Old', updatedAt: null }
};

const group = (name: string, rows: SessionRow[], ticket = false): SessionGroup => ({
  folder: `/code/worktrees/stack/${name}`,
  name,
  head: name,
  rows,
  ticket: ticket ? { number: 1, title: name } : null
});

const root = (rows: SessionRow[]): SessionGroup => ({
  folder: null,
  name: 'Stack',
  head: 'main',
  rows,
  ticket: null
});

const names = (groups: SessionGroup[]) => groups.map((each) => each.name);

describe('sidebar activity', () => {
  it('keeps a ticket worktree active even without a session', () => {
    expect(names(partitionGroups([group('fix-1', [past], true)]).active)).toEqual(['fix-1']);
  });

  it('keeps a worktree where an agent is alive active', () => {
    expect(names(partitionGroups([group('stack-48', [open('working')])]).active)).toEqual([
      'stack-48'
    ]);
  });

  it('puts a worktree with only past or ended sessions with the others', () => {
    const quiet = [group('rosy-dune', [past]), group('stack-48', [open('ended')])];

    expect(names(partitionGroups(quiet).others)).toEqual(['rosy-dune', 'stack-48']);
  });

  it('puts the project folder with the others unless an agent is alive there', () => {
    const { active, others } = partitionGroups([root([past]), group('fix-1', [], true)]);

    expect([names(active), names(others)]).toEqual([['fix-1'], ['Stack']]);
    expect(names(partitionGroups([root([open('waiting')])]).active)).toEqual(['Stack']);
  });

  it('lists first what waits for the user, then what works, then the rest', () => {
    const groups = [
      group('idle', [open('idle')], true),
      group('quiet', [], true),
      group('working', [open('working')], true),
      group('waiting', [open('waiting')], true)
    ];

    expect(names(partitionGroups(groups).active)).toEqual(['waiting', 'working', 'idle', 'quiet']);
  });

  it('gives a worktree the most urgent status of its live sessions', () => {
    expect(liveStatus(group('fix-1', [open('working'), open('waiting'), past]))).toBe('waiting');
  });

  it('gives no status to a worktree without a live session', () => {
    expect(liveStatus(group('fix-1', [past, open('ended')]))).toBeNull();
  });

  it('treats a failed agent as needing the user', () => {
    expect(liveStatus(group('fix-1', [open('working'), open('failed')]))).toBe('failed');
  });

  it('keeps active a worktree that holds what the user is looking at', () => {
    const quiet = group('rosy-dune', [past]);

    expect(names(partitionGroups([quiet], (each) => each === quiet).active)).toEqual(['rosy-dune']);
  });

  it('gives a project the most urgent status of its worktrees', () => {
    const groups = [group('a', [open('working')]), root([open('waiting')]), group('b', [past])];

    expect(mostUrgent(groups)).toBe('waiting');
  });

  it('gives no status to a project where no agent is alive', () => {
    expect(mostUrgent([group('a', [past]), root([])])).toBeNull();
  });
});
