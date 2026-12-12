import { describe, expect, it } from 'vitest';
import { FakeTicketWorktrees } from '#lib/backend/fake-ticket-worktrees.js';
import { TicketLaunch } from './ticket-launch.svelte.js';

const ticket = {
  number: 58846,
  title: 'Validate credit memo amount',
  author: 'eberhault',
  openedAt: '2026-12-03T16:15:58Z',
  url: 'https://github.com/Sylius/Sylius/issues/58846'
};

function setup() {
  const worktrees = new FakeTicketWorktrees();
  const started: { project: string; folder: string; draft: string }[] = [];
  const failures: string[] = [];
  const opened: string[] = [];
  const reloading = { forever: false };
  const shown = { already: false };
  let waiting: Promise<void> | null = null;
  const launch = new TicketLaunch(
    worktrees,
    async (project, worktree) => {
      if (waiting) await waiting;
      const failure = failures.shift();
      if (failure) throw new Error(failure);
      if (shown.already) return null;
      const session = { project, folder: worktree.path, draft: '' };
      started.push(session);
      return session;
    },
    (project) => {
      opened.push(project);
      return reloading.forever ? new Promise<void>(() => {}) : undefined;
    }
  );
  const holdStart = () => {
    let release: () => void = () => {};
    waiting = new Promise((resolve) => {
      release = resolve;
    });
    return () => {
      waiting = null;
      release();
    };
  };
  return { worktrees, started, failures, opened, reloading, shown, holdStart, launch };
}

describe('launching an agent on a ticket', () => {
  it('proposes the default base and a branch named after the ticket', async () => {
    const { launch } = setup();

    await launch.prepare('/code/shop', ticket);

    expect([launch.ticket, launch.base, launch.branch]).toEqual([
      ticket,
      'main',
      'fix/#58846-validate-credit-memo-amount'
    ]);
  });

  it('falls back to main when the project has no default base', async () => {
    const { worktrees, launch } = setup();
    worktrees.base = null;

    await launch.prepare('/code/shop', ticket);

    expect(launch.base).toBe('main');
  });

  it('opens the worktree with the chosen base and branch', async () => {
    const { worktrees, launch } = setup();
    await launch.prepare('/code/shop', ticket);
    launch.base = 'develop';
    launch.branch = 'feat/#58846-credit-memo';

    await launch.launch();

    expect(worktrees.opened).toEqual([
      {
        project: '/code/shop',
        ticket: 58846,
        base: 'develop',
        branch: 'feat/#58846-credit-memo'
      }
    ]);
  });

  it('starts the agent in the worktree with the ticket in the message box', async () => {
    const { started, launch } = setup();
    await launch.prepare('/code/shop', ticket);

    await launch.launch();

    expect(started).toEqual([
      {
        project: '/code/shop',
        folder: '/code/worktrees/shop/fix-58846-validate-credit-memo-amount',
        draft:
          'Work on ticket #58846: Validate credit memo amount\nhttps://github.com/Sylius/Sylius/issues/58846'
      }
    ]);
    expect(launch.ticket).toBeNull();
  });

  it('keeps the dialog open and says why when the worktree cannot be opened', async () => {
    const { worktrees, started, launch } = setup();
    worktrees.failure = 'git refused: a branch named fix/#58846-ticket already exists';
    await launch.prepare('/code/shop', ticket);

    await launch.launch();

    expect([launch.ticket, launch.failure, started]).toEqual([
      ticket,
      'git refused: a branch named fix/#58846-ticket already exists',
      []
    ]);
  });

  it('forgets the ticket when cancelled', async () => {
    const { launch } = setup();
    await launch.prepare('/code/shop', ticket);

    launch.cancel();

    expect(launch.ticket).toBeNull();
  });

  it('only starts the agent again when the worktree is already open', async () => {
    const { worktrees, started, failures, launch } = setup();
    failures.push('claude could not start');
    await launch.prepare('/code/shop', ticket);
    await launch.launch();

    await launch.launch();

    expect([worktrees.opened.length, started.length, launch.ticket]).toEqual([1, 1, null]);
  });

  it('cannot be closed while it opens the worktree', async () => {
    const { holdStart, launch } = setup();
    await launch.prepare('/code/shop', ticket);
    const release = holdStart();
    const launching = launch.launch();

    launch.cancel();

    expect(launch.ticket).toEqual(ticket);
    release();
    await launching;
  });

  it('keeps the ticket picked last when an older plan answers late', async () => {
    const { worktrees, launch } = setup();
    const release = worktrees.hold();
    const older = launch.prepare('/code/shop', { ...ticket, number: 1, title: 'Older' });
    await launch.prepare('/code/shop', ticket);

    release();
    await older;

    expect(launch.ticket).toEqual(ticket);
  });

  it('says a ticket was opened once its agent starts', async () => {
    const { opened, launch } = setup();
    await launch.prepare('/code/shop', ticket);

    await launch.launch();

    expect(opened).toEqual(['/code/shop']);
  });

  it('continues a started ticket on its branch without asking', async () => {
    const { worktrees, started, opened, launch } = setup();
    const work = {
      ticket: 58846,
      branch: 'feat/#58846-renamed',
      title: 'Validate credit memo amount',
      worktree: '/code/worktrees/shop/feat-58846-renamed'
    };

    await launch.resume('/code/shop', ticket, work);

    expect([worktrees.opened, started.map((each) => each.folder), opened, launch.ticket]).toEqual([
      [{ project: '/code/shop', ticket: 58846, base: 'main', branch: 'feat/#58846-renamed' }],
      ['/code/worktrees/shop/feat-58846-renamed'],
      ['/code/shop'],
      null
    ]);
  });

  it('lets the caller say why a started ticket could not continue', async () => {
    const { worktrees, launch } = setup();
    worktrees.failure = 'git refused: no such branch';

    await expect(
      launch.resume('/code/shop', ticket, {
        ticket: 58846,
        branch: 'fix/#58846-x',
        title: 'Validate credit memo amount',
        worktree: null
      })
    ).rejects.toThrow('git refused: no such branch');
  });

  it('asks for a base and a branch before starting a new ticket', async () => {
    const { worktrees, launch } = setup();

    await launch.act('/code/shop', ticket, { kind: 'new' });

    expect([launch.ticket, worktrees.opened]).toEqual([ticket, []]);
  });

  it('continues a started ticket right away', async () => {
    const { worktrees, launch } = setup();
    const work = {
      ticket: 58846,
      branch: 'fix/#58846-x',
      title: 'Validate credit memo amount',
      worktree: null
    };

    await launch.act('/code/shop', ticket, { kind: 'paused', work });

    expect([launch.ticket, worktrees.opened.map((each) => each.branch)]).toEqual([
      null,
      ['fix/#58846-x']
    ]);
  });

  it('continues a started ticket only once when asked twice', async () => {
    const { worktrees, holdStart, launch } = setup();
    const work = {
      ticket: 58846,
      branch: 'fix/#58846-x',
      title: 'Validate credit memo amount',
      worktree: null
    };
    const release = holdStart();

    const first = launch.resume('/code/shop', ticket, work);
    const second = launch.resume('/code/shop', ticket, work);
    release();
    await Promise.all([first, second]);

    expect(worktrees.opened).toHaveLength(1);
  });

  it('drops a start still being planned once another ticket continues', async () => {
    const { worktrees, launch } = setup();
    const release = worktrees.hold();
    const planning = launch.prepare('/code/shop', { ...ticket, number: 1 });

    await launch.resume('/code/shop', ticket, {
      ticket: 58846,
      branch: 'fix/#58846-x',
      title: 'Validate credit memo amount',
      worktree: null
    });
    release();
    await planning;

    expect(launch.ticket).toBeNull();
  });

  it('closes once the agent starts, without waiting for the progress to reload', async () => {
    const { reloading, launch } = setup();
    reloading.forever = true;
    await launch.prepare('/code/shop', ticket);

    await launch.launch();

    expect([launch.ticket, launch.opening]).toEqual([null, false]);
  });

  it('returns to the session already open on a ticket without touching its message box', async () => {
    const { shown, opened, launch } = setup();
    shown.already = true;
    const work = {
      ticket: 58846,
      branch: 'fix/#58846-x',
      title: 'Validate credit memo amount',
      worktree: '/code/worktrees/shop/fix-58846-x'
    };

    await launch.resume('/code/shop', ticket, work);

    expect(opened).toEqual(['/code/shop']);
  });
});
