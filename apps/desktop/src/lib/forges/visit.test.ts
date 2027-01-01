import { describe, expect, it } from 'vitest';
import { FakeForgeLists } from '#lib/backend/fake-forge-lists.js';
import { FakeForgeLocator } from '#lib/backend/fake-forge-locator.js';
import { ProjectForges } from './project-forges.svelte.js';
import { ProjectLists } from './project-lists.svelte.js';
import { visit } from './visit.js';

const sylius = { forge: { kind: 'github' as const, host: 'github.com' }, path: 'Sylius/Sylius' };

function setup() {
  const locator = new FakeForgeLocator();
  const backend = new FakeForgeLists();
  return {
    locator,
    backend,
    forges: new ProjectForges(locator),
    lists: new ProjectLists(backend)
  };
}

describe('visiting a project', () => {
  it('locates its forge and reloads the list it shows', async () => {
    const { locator, backend, forges, lists } = setup();
    locator.located.set('/code/sylius', sylius);
    await lists.show('/code/sylius', 'tickets');
    backend.asked = [];

    await visit('/code/sylius', forges, lists);

    expect([forges.of('/code/sylius'), backend.asked]).toEqual([sylius, ['/code/sylius']]);
  });

  it('loads no list for a project without a forge', async () => {
    const { backend, forges, lists } = setup();
    await lists.show('/code/notes', 'tickets');
    backend.asked = [];

    await visit('/code/notes', forges, lists);

    expect(backend.asked).toEqual([]);
  });

  it('loads its tickets for its home even when no list was shown', async () => {
    const { locator, backend, forges, lists } = setup();
    locator.located.set('/code/sylius', sylius);
    const ticket = {
      number: 1,
      title: 'Cart',
      body: '',
      author: 'a',
      openedAt: '2026-12-10T08:00:00Z',
      url: 'https://github.com/Sylius/Sylius/issues/1'
    };
    backend.tickets_ = [ticket];

    await visit('/code/sylius', forges, lists);

    expect(lists.ticketsOf('/code/sylius').items).toEqual([ticket]);
  });
});
