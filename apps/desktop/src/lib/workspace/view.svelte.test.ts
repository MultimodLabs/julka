import { describe, expect, it } from 'vitest';
import { View } from './view.svelte.js';

describe('view', () => {
  it('shows one thing at a time', () => {
    const view = new View();

    view.showSession('/shop', 4);
    view.showPast('/shop', 's-1');

    expect([view.project, view.session, view.past]).toEqual(['/shop', null, 's-1']);
    expect(view.showsProjectAlone('/shop')).toBe(false);
    view.showProject('/shop');
    expect(view.showsProjectAlone('/shop')).toBe(true);
  });

  it('gives a different key to every different view', () => {
    const view = new View();
    view.showProject('/a|1');
    const project = view.key();
    view.showSession('/a', 1);
    const session = view.key();
    view.showPast('/a', 'null');
    const past = view.key();
    view.clear();

    expect(new Set([project, session, past, view.key()]).size).toBe(4);
  });

  it('drops the session in view only when it is that session', () => {
    const view = new View();
    view.showSession('/shop', 4);

    view.dropSession(5);
    expect(view.session).toBe(4);
    view.dropSession(4);

    expect([view.project, view.session]).toEqual(['/shop', null]);
  });

  it('shows nothing once cleared', () => {
    const view = new View();
    view.showPast('/shop', 's-1');

    view.clear();

    expect([view.project, view.session, view.past]).toEqual([null, null, null]);
  });
});
