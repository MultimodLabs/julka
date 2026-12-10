import { describe, expect, it } from 'vitest';
import { Unfolded } from './unfolded.svelte.js';

describe('Unfolded', () => {
  it('keeps everything folded at first', () => {
    expect(new Unfolded().isOpen('work:1')).toBe(false);
  });

  it('remembers what the user unfolds and folds again', () => {
    const unfolded = new Unfolded();

    unfolded.set('work:1', true);
    unfolded.set('tool:2', true);
    unfolded.set('tool:2', false);

    expect([unfolded.isOpen('work:1'), unfolded.isOpen('tool:2')]).toEqual([true, false]);
  });

  it('opens what must be seen even when the user folded it', () => {
    expect(new Unfolded().isOpen('tool:3', true)).toBe(true);
  });
});
