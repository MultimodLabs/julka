import { describe, expect, it } from 'vitest';
import { folderName, samePath, shortenPath } from './paths.js';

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

  it('sees the same folder whatever its trailing separator', () => {
    expect(samePath('/code/julka/', '/code/julka')).toBe(true);
  });

  it('sees the same Windows folder whatever its separators and drive case', () => {
    expect(samePath('c:\\code\\julka', 'C:/code/julka')).toBe(true);
  });

  it('tells different folders apart', () => {
    expect(samePath('/code/julka', '/code/julka-wt')).toBe(false);
  });

  it('names a folder by its last part', () => {
    expect(folderName('/code/julka/worktrees/56064/')).toBe('56064');
    expect(folderName('C:\\code\\shop')).toBe('shop');
  });
});
