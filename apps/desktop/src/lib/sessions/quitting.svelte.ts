import type { AppLifecycle } from '#lib/backend/backend.js';
import type { SessionRegistry } from './registry.svelte.js';
import type { SessionStatus } from './status.js';

const AT_WORK: readonly SessionStatus[] = ['starting', 'working', 'waiting'];

export class Quitting {
  asking = $state(false);
  stopping = $state(false);
  working = $state(0);
  failure = $state<string | null>(null);

  constructor(
    private readonly registry: SessionRegistry,
    private readonly lifecycle: AppLifecycle
  ) {}

  async request(): Promise<void> {
    if (this.stopping) return;
    const working = [...this.registry.sessions.values()].filter((session) =>
      AT_WORK.includes(session.status)
    ).length;
    if (working === 0) {
      await this.confirm();
      return;
    }
    this.working = working;
    this.failure = null;
    this.asking = true;
  }

  async confirm(): Promise<void> {
    this.asking = false;
    this.stopping = true;
    try {
      await this.lifecycle.quit();
    } catch (error) {
      this.failure = error instanceof Error ? error.message : String(error);
      this.asking = true;
    } finally {
      this.stopping = false;
    }
  }

  cancel(): void {
    this.asking = false;
  }
}
