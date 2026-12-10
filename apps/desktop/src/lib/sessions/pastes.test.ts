import { describe, expect, it } from 'vitest';
import { linesOf } from './pastes.js';

describe('pastes', () => {
  it('counts the lines of a paste', () => {
    expect(linesOf({ content: '', lines: 0 })).toBe('empty');
    expect(linesOf({ content: 'one', lines: 1 })).toBe('1 line');
    expect(linesOf({ content: 'one\ntwo', lines: 2 })).toBe('2 lines');
  });
});
