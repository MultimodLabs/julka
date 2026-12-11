import { SvelteMap } from 'svelte/reactivity';
import type { ForgeAddress } from '#lib/bindings.js';
import type { ForgeLocator } from '#lib/backend/backend.js';

export class ProjectForges {
  private readonly located = new SvelteMap<string, ForgeAddress | null>();
  private readonly requests: Record<string, number> = {};

  constructor(private readonly locator: ForgeLocator) {}

  of(project: string): ForgeAddress | null | undefined {
    return this.located.get(project);
  }

  async locate(project: string): Promise<void> {
    const request = (this.requests[project] ?? 0) + 1;
    this.requests[project] = request;
    const address = await this.locator.locate(project).catch(() => null);
    if (this.requests[project] === request) {
      this.located.set(project, address);
    }
  }
}
