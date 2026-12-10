import { SvelteMap } from 'svelte/reactivity';
import type { SessionId } from '#lib/bindings.js';
import type { SessionRegistry } from '#lib/sessions/registry.svelte.js';
import type { Session } from '#lib/sessions/session.svelte.js';

export class OpenSessions {
  private readonly open = new SvelteMap<string, SessionId[]>();

  constructor(private readonly registry: SessionRegistry) {}

  of(path: string): Session[] {
    return (this.open.get(path) ?? []).flatMap((id) => this.registry.sessions.get(id) ?? []);
  }

  add(path: string, id: SessionId): void {
    this.open.set(path, [...(this.open.get(path) ?? []), id]);
  }

  remove(path: string, id: SessionId): void {
    this.open.set(
      path,
      (this.open.get(path) ?? []).filter((open) => open !== id)
    );
  }

  projectOf(id: SessionId): string | undefined {
    return [...this.open].find(([, ids]) => ids.includes(id))?.[0];
  }

  forgetProject(path: string): void {
    this.open.delete(path);
  }
}
