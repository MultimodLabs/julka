import { SvelteMap } from 'svelte/reactivity';
import type { PullRequest, Ticket } from '#lib/bindings.js';
import type { ForgeLists } from '#lib/backend/backend.js';

export type Tab = 'home' | 'tickets' | 'pullRequests';
type ListTab = Exclude<Tab, 'home'>;

export type Listing<T> = { items: T[] | null; failure: string | null; loading: boolean };

const EMPTY = { items: null, failure: null, loading: false };

type Slots<T> = SvelteMap<string, Listing<T>>;

export class ProjectLists {
  private readonly tabs = new SvelteMap<string, Tab>();
  private readonly tickets: Slots<Ticket> = new SvelteMap();
  private readonly pullRequests: Slots<PullRequest> = new SvelteMap();
  private readonly requests: Record<string, number> = {};

  constructor(private readonly backend: ForgeLists) {}

  tabOf(project: string): Tab {
    return this.tabs.get(project) ?? 'home';
  }

  ticketsOf(project: string): Listing<Ticket> {
    return this.tickets.get(project) ?? EMPTY;
  }

  pullRequestsOf(project: string): Listing<PullRequest> {
    return this.pullRequests.get(project) ?? EMPTY;
  }

  async show(project: string, tab: Tab): Promise<void> {
    this.tabs.set(project, tab);
    if (tab !== 'home') {
      await this.load(project, tab);
    }
  }

  revisit(project: string): Promise<void> {
    return this.show(project, this.tabOf(project));
  }

  private load(project: string, tab: ListTab): Promise<void> {
    return tab === 'tickets'
      ? this.refill(this.tickets, project, tab, () => this.backend.tickets(project))
      : this.refill(this.pullRequests, project, tab, () => this.backend.pullRequests(project));
  }

  private async refill<T>(
    slots: Slots<T>,
    project: string,
    tab: ListTab,
    fetch: () => Promise<T[]>
  ): Promise<void> {
    const slot = key(project, tab);
    const request = (this.requests[slot] ?? 0) + 1;
    this.requests[slot] = request;
    const shown = slots.get(project) ?? EMPTY;
    slots.set(project, { ...shown, loading: true });
    const listing = await fetch().then(
      (items) => ({ items, failure: null, loading: false }),
      (error: unknown) => ({
        items: slots.get(project)?.items ?? null,
        failure: error instanceof Error ? error.message : String(error),
        loading: false
      })
    );
    if (this.requests[slot] === request) {
      slots.set(project, listing);
    }
  }
}

function key(project: string, tab: ListTab): string {
  return `${tab}:${project}`;
}
