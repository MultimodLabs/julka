import { describe, expect, it } from 'vitest';
import { forgeLabel } from './label.js';

describe('forge label', () => {
  it('names GitHub and the project path', () => {
    expect(
      forgeLabel({ forge: { kind: 'github', host: 'github.com' }, path: 'Sylius/Sylius' })
    ).toBe('GitHub · Sylius/Sylius');
  });

  it('names a GitLab instance by its host', () => {
    expect(
      forgeLabel({ forge: { kind: 'gitlab', host: 'gitlab.acseo.co' }, path: 'amp/amp' })
    ).toBe('GitLab gitlab.acseo.co · amp/amp');
  });

  it('names gitlab.com without repeating its host', () => {
    expect(
      forgeLabel({ forge: { kind: 'gitlab', host: 'gitlab.com' }, path: 'inkscape/inkscape' })
    ).toBe('GitLab · inkscape/inkscape');
  });
});
