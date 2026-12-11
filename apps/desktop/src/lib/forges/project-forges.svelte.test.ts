import { describe, expect, it } from 'vitest';
import { FakeForgeLocator } from '#lib/backend/fake-forge-locator.js';
import { ProjectForges } from './project-forges.svelte.js';

const sylius = { forge: { kind: 'github' as const, host: 'github.com' }, path: 'Sylius/Sylius' };

function setup() {
  const locator = new FakeForgeLocator();
  return { locator, forges: new ProjectForges(locator) };
}

describe('project forges', () => {
  it('knows nothing about a project before looking it up', () => {
    const { forges } = setup();

    expect(forges.of('/code/sylius')).toBeUndefined();
  });

  it('gives the forge found for a project', async () => {
    const { locator, forges } = setup();
    locator.located.set('/code/sylius', sylius);

    await forges.locate('/code/sylius');

    expect(forges.of('/code/sylius')).toEqual(sylius);
  });

  it('says a project has no forge when none is found', async () => {
    const { forges } = setup();

    await forges.locate('/code/notes');

    expect(forges.of('/code/notes')).toBeNull();
  });

  it('treats a failed lookup as no forge', async () => {
    const { locator, forges } = setup();
    locator.failure = 'git is broken';

    await forges.locate('/code/sylius');

    expect(forges.of('/code/sylius')).toBeNull();
  });

  it('looks the forge up again, in case the remote changed', async () => {
    const { locator, forges } = setup();
    await forges.locate('/code/sylius');
    locator.located.set('/code/sylius', sylius);

    await forges.locate('/code/sylius');

    expect(forges.of('/code/sylius')).toEqual(sylius);
  });

  it('keeps the latest lookup when an older one answers last', async () => {
    const { locator, forges } = setup();
    const older = locator.hold('/code/sylius');
    const first = forges.locate('/code/sylius');
    locator.located.set('/code/sylius', sylius);
    await forges.locate('/code/sylius');

    older.answer(null);
    await first;

    expect(forges.of('/code/sylius')).toEqual(sylius);
  });
});
