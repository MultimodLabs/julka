import { describe, expect, it } from 'vitest';
import { FakeForgeLists } from '#lib/backend/fake-forge-lists.js';
import { FakeForgeLocator } from '#lib/backend/fake-forge-locator.js';
import { FakeTicketWorktrees } from '#lib/backend/fake-ticket-worktrees.js';
import { ProjectForges } from './project-forges.svelte.js';
import { ProjectLists } from './project-lists.svelte.js';
import { visit } from './visit.js';

const sylius = { forge: { kind: 'github' as const, host: 'github.com' }, path: 'Sylius/Sylius' };

function setup() {
  const locator = new FakeForgeLocator();
  const backend = new FakeForgeLists();
  const worktrees = new FakeTicketWorktrees();
  return {
    locator,
    backend,
    worktrees,
    forges: new ProjectForges(locator),
    lists: new ProjectLists(backend, worktrees)
  };
}

describe('visiting a project', () => {
  it('locates its forge and reloads the list it shows', async () => {
    const { locator, backend, forges, lists } = setup();
    locator.located.set('/code/sylius', sylius);
    await lists.show('/code/sylius', 'tickets');
    backend.asked = [];

    await visit('/code/sylius', forges, lists);

    expect([forges.of('/code/sylius'), backend.asked]).toEqual([
      sylius,
      ['/code/sylius', '/code/sylius']
    ]);
  });

  it('loads no list for a project without a forge', async () => {
    const { backend, forges, lists } = setup();
    await lists.show('/code/notes', 'tickets');
    backend.asked = [];

    await visit('/code/notes', forges, lists);

    expect(backend.asked).toEqual([]);
  });

  it('loads the progress of its tickets even on its home tab', async () => {
    const { locator, worktrees, forges, lists } = setup();
    locator.located.set('/code/sylius', sylius);
    const started = { ticket: 1, branch: 'fix/#1-x', title: 'Cart', worktree: '/code/w/fix-1-x' };
    worktrees.started('/code/sylius', [started]);

    await visit('/code/sylius', forges, lists);

    expect(lists.workOf('/code/sylius')).toEqual([started]);
  });

  it('loads its tickets for its home even when no list was shown', async () => {
    const { locator, backend, forges, lists } = setup();
    locator.located.set('/code/sylius', sylius);
    const ticket = {
      number: 1,
      title: 'Cart',
      author: 'a',
      openedAt: '2026-12-10T08:00:00Z',
      url: 'https://github.com/Sylius/Sylius/issues/1'
    };
    backend.tickets_ = [ticket];

    await visit('/code/sylius', forges, lists);

    expect(lists.ticketsOf('/code/sylius').items).toEqual([ticket]);
  });
});
