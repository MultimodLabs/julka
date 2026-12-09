import { describe, expect, it } from 'vitest';
import { shortenPath } from './paths.js';

describe('shortenPath', () => {
  it.each([
    ['/Users/me/code/julka', '/Users/me', '~/code/julka'],
    ['/Users/me/', '/Users/me', '~'],
    ['/Users/me', '/Users/me', '~'],
    ['C:\\Users\\julien\\sylius', 'C:\\Users\\julien', '~\\sylius'],
    ['/Users/meow/code', '/Users/me', '/Users/meow/code'],
    ['/opt/code', '/Users/me', '/opt/code'],
    ['/Users/me/code', null, '/Users/me/code']
  ])('shows %s under %s as %s', (path, home, shown) => {
    expect(shortenPath(path, home)).toBe(shown);
  });
});
