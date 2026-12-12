import { describe, expect, it } from 'vitest';
import { FakeForgeLists } from '#lib/backend/fake-forge-lists.js';
import { FakeTicketWorktrees } from '#lib/backend/fake-ticket-worktrees.js';
import { ProjectLists } from './project-lists.svelte.js';

const ticket = (number: number) => ({
  number,
  title: `Ticket ${number}`,
  author: 'eberhault',
  openedAt: '2026-12-03T16:15:58Z',
  url: `https://github.com/Sylius/Sylius/issues/${number}`
});

const pull = (number: number) => ({
  ...ticket(number),
  url: `https://github.com/Sylius/Sylius/pull/${number}`,
  branch: `fix/#${number}-work`
});

function setup() {
  const backend = new FakeForgeLists();
  const worktrees = new FakeTicketWorktrees();
  return { backend, worktrees, lists: new ProjectLists(backend, worktrees) };
}

const work = (number: number) => ({
  ticket: number,
  branch: `fix/#${number}-work`,
  title: `Ticket ${number}`,
  worktree: `/code/worktrees/sylius/fix-${number}-work`
});

describe('project lists', () => {
  it('shows the home tab of a project first', () => {
    const { lists } = setup();

    expect(lists.tabOf('/code/sylius')).toBe('home');
  });

  it('loads the tickets when their tab opens', async () => {
    const { backend, lists } = setup();
    backend.tickets_ = [ticket(1)];

    await lists.show('/code/sylius', 'tickets');

    expect(lists.tabOf('/code/sylius')).toBe('tickets');
    expect(lists.ticketsOf('/code/sylius')).toEqual({
      items: [ticket(1)],
      failure: null,
      loading: false
    });
  });

  it('loads the pull requests when their tab opens', async () => {
    const { backend, lists } = setup();
    backend.pullRequests_ = [pull(2)];

    await lists.show('/code/sylius', 'pullRequests');

    expect(lists.pullRequestsOf('/code/sylius').items).toEqual([pull(2)]);
  });

  it('loads nothing for the home tab', async () => {
    const { backend, lists } = setup();

    await lists.show('/code/sylius', 'home');

    expect(backend.asked).toEqual([]);
  });

  it('keeps the last list on screen while it loads again', async () => {
    const { backend, lists } = setup();
    backend.tickets_ = [ticket(1)];
    await lists.show('/code/sylius', 'tickets');
    const release = backend.hold();

    const loading = lists.show('/code/sylius', 'tickets');

    expect(lists.ticketsOf('/code/sylius')).toEqual({
      items: [ticket(1)],
      failure: null,
      loading: true
    });
    release();
    await loading;
  });

  it('says why a list could not load', async () => {
    const { backend, lists } = setup();
    backend.failure = 'gitlab.acseo.co is not supported yet';

    await lists.show('/code/amp', 'tickets');

    expect(lists.ticketsOf('/code/amp')).toEqual({
      items: null,
      failure: 'gitlab.acseo.co is not supported yet',
      loading: false
    });
  });

  it('keeps the latest answer when an older one arrives last', async () => {
    const { backend, lists } = setup();
    const release = backend.hold();
    const older = lists.show('/code/sylius', 'tickets');
    backend.tickets_ = [ticket(2)];
    await lists.show('/code/sylius', 'tickets');

    release();
    await older;

    expect(lists.ticketsOf('/code/sylius').items).toEqual([ticket(2)]);
  });

  it('remembers the tab of each project', async () => {
    const { lists } = setup();

    await lists.show('/code/sylius', 'pullRequests');

    expect([lists.tabOf('/code/sylius'), lists.tabOf('/code/amp')]).toEqual([
      'pullRequests',
      'home'
    ]);
  });

  it('reloads the open tab when the project is shown again', async () => {
    const { backend, lists } = setup();
    await lists.show('/code/sylius', 'tickets');
    backend.tickets_ = [ticket(3)];

    await lists.revisit('/code/sylius');

    expect(lists.ticketsOf('/code/sylius').items).toEqual([ticket(3)]);
  });

  it('keeps the list on screen when a reload fails', async () => {
    const { backend, lists } = setup();
    backend.tickets_ = [ticket(1)];
    await lists.show('/code/sylius', 'tickets');
    backend.failure = 'the forge did not answer: timeout';

    await lists.show('/code/sylius', 'tickets');

    expect(lists.ticketsOf('/code/sylius')).toEqual({
      items: [ticket(1)],
      failure: 'the forge did not answer: timeout',
      loading: false
    });
  });

  it('gives a ticket opened in a worktree its progress', async () => {
    const { backend, worktrees, lists } = setup();
    backend.tickets_ = [ticket(1)];
    worktrees.started('/code/sylius', [work(1)]);

    await lists.show('/code/sylius', 'tickets');

    expect(lists.statusOf('/code/sylius', ticket(1))).toEqual({ kind: 'working', work: work(1) });
  });

  it('tells a ticket is in review from the pull requests, even before their tab opens', async () => {
    const { backend, worktrees, lists } = setup();
    backend.tickets_ = [ticket(1)];
    backend.pullRequests_ = [pull(1)];
    worktrees.started('/code/sylius', [work(1)]);

    await lists.show('/code/sylius', 'tickets');

    expect(lists.statusOf('/code/sylius', ticket(1)).kind).toBe('review');
  });

  it('reloads the progress of tickets once one was opened', async () => {
    const { backend, worktrees, lists } = setup();
    backend.tickets_ = [ticket(1)];
    await lists.show('/code/sylius', 'tickets');
    worktrees.started('/code/sylius', [work(1)]);

    await lists.reloadWork('/code/sylius');

    expect(lists.statusOf('/code/sylius', ticket(1)).kind).toBe('working');
  });

  it('keeps the progress of tickets apart for each project', async () => {
    const { backend, worktrees, lists } = setup();
    backend.tickets_ = [ticket(1)];
    worktrees.started('/code/sylius', [work(1)]);

    await lists.show('/code/sylius', 'tickets');

    expect(lists.statusOf('/code/stack', ticket(1))).toEqual({ kind: 'new' });
  });

  it('keeps the progress it knew when it cannot reload it', async () => {
    const { backend, worktrees, lists } = setup();
    backend.tickets_ = [ticket(1)];
    worktrees.started('/code/sylius', [work(1)]);
    await lists.show('/code/sylius', 'tickets');
    worktrees.workFailure = 'the project list is unavailable: locked';

    await lists.reloadWork('/code/sylius');

    expect(lists.statusOf('/code/sylius', ticket(1)).kind).toBe('working');
  });

  it('keeps the latest progress when an older reload answers last', async () => {
    const { backend, worktrees, lists } = setup();
    backend.tickets_ = [ticket(1)];
    const release = worktrees.hold();
    const older = lists.show('/code/sylius', 'tickets');
    worktrees.started('/code/sylius', [work(1)]);
    await lists.reloadWork('/code/sylius');

    release();
    await older;

    expect(lists.statusOf('/code/sylius', ticket(1)).kind).toBe('working');
  });

  it('reads the pull requests for the ticket progress without filling their tab', async () => {
    const { backend, worktrees, lists } = setup();
    backend.tickets_ = [ticket(1)];
    backend.pullRequests_ = [pull(1)];
    worktrees.started('/code/sylius', [work(1)]);

    await lists.show('/code/sylius', 'tickets');

    expect([
      lists.statusOf('/code/sylius', ticket(1)).kind,
      lists.pullRequestsOf('/code/sylius').items
    ]).toEqual(['review', null]);
  });
});
