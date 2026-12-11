import type { ForgeAddress } from '#lib/bindings.js';
import type { ForgeLocator } from './backend.js';

type Answer = (address: ForgeAddress | null) => void;

export class FakeForgeLocator implements ForgeLocator {
  located = new Map<string, ForgeAddress>();
  failure: string | null = null;
  private readonly held = new Map<string, Promise<ForgeAddress | null>>();

  hold(project: string): { answer: Answer } {
    let answer: Answer = () => {};
    this.held.set(
      project,
      new Promise((resolve) => {
        answer = resolve;
      })
    );
    return { answer: (address) => answer(address) };
  }

  locate(project: string): Promise<ForgeAddress | null> {
    const held = this.held.get(project);
    if (held) {
      this.held.delete(project);
      return held;
    }
    return this.failure === null
      ? Promise.resolve(this.located.get(project) ?? null)
      : Promise.reject(new Error(this.failure));
  }
}
