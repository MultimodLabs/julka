import { describe, expect, it } from 'vitest';
import { togglesSidebar } from './shortcuts.js';

function press(
  key: string,
  modifiers: {
    metaKey?: boolean;
    ctrlKey?: boolean;
    shiftKey?: boolean;
    altKey?: boolean;
    repeat?: boolean;
  } = {}
) {
  return {
    key,
    metaKey: false,
    ctrlKey: false,
    shiftKey: false,
    altKey: false,
    repeat: false,
    ...modifiers
  };
}

describe('sidebar shortcut', () => {
  it('is Cmd+B on macOS and leaves Ctrl+B to the text fields', () => {
    expect(togglesSidebar(press('b', { metaKey: true }), 'mac')).toBe(true);
    expect(togglesSidebar(press('b', { ctrlKey: true }), 'mac')).toBe(false);
  });

  it('is Ctrl+B elsewhere', () => {
    expect(togglesSidebar(press('b', { ctrlKey: true }), 'other')).toBe(true);
    expect(togglesSidebar(press('b', { metaKey: true }), 'other')).toBe(false);
  });

  it('ignores B alone and other keys', () => {
    expect(togglesSidebar(press('b'), 'mac')).toBe(false);
    expect(togglesSidebar(press('k', { metaKey: true }), 'mac')).toBe(false);
  });

  it('ignores the shortcut with Shift or Alt, or held down', () => {
    expect(togglesSidebar(press('b', { metaKey: true, shiftKey: true }), 'mac')).toBe(false);
    expect(togglesSidebar(press('b', { metaKey: true, altKey: true }), 'mac')).toBe(false);
    expect(togglesSidebar(press('b', { metaKey: true, repeat: true }), 'mac')).toBe(false);
  });
});
