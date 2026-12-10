import { SvelteSet } from 'svelte/reactivity';

export class Unfolded {
  #open = new SvelteSet<string>();

  isOpen(key: string, forced = false): boolean {
    return forced || this.#open.has(key);
  }

  set(key: string, open: boolean): void {
    if (open) {
      this.#open.add(key);
    } else {
      this.#open.delete(key);
    }
  }
}
