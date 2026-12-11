import { SvelteMap } from 'svelte/reactivity';
import type { PullRequest, Ticket } from '#lib/bindings.js';
import type { ForgeLists } from '#lib/backend/backend.js';

export type Tab = 'home' | 'tickets' | 'pullRequests';
type ListTab = Exclude<Tab, 'home'>;

export type Listing<T> = { items: T[] | null; failure: string | null; loading: boolean };

const EMPTY = { items: null, failure: null, loading: false };

export class ProjectLists {
  private readonly tabs = new SvelteMap<string, Tab>();
  private readonly listings = new SvelteMap<string, Listing<Ticket | PullRequest>>();
  private readonly requests: Record<string, number> = {};

  constructor(private readonly backend: ForgeLists) {}

  tabOf(project: string): Tab {
    return this.tabs.get(project) ?? 'home';
  }

  ticketsOf(project: string): Listing<Ticket> {
    return this.listings.get(key(project, 'tickets')) ?? EMPTY;
  }

  pullRequestsOf(project: string): Listing<PullRequest> {
    return this.listings.get(key(project, 'pullRequests')) ?? EMPTY;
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

  private async load(project: string, tab: ListTab): Promise<void> {
    const slot = key(project, tab);
    const request = (this.requests[slot] ?? 0) + 1;
    this.requests[slot] = request;
    const shown = this.listings.get(slot) ?? EMPTY;
    this.listings.set(slot, { ...shown, loading: true });
    const listing = await this.fetch(project, tab).then(
      (items) => ({ items, failure: null, loading: false }),
      (error: unknown) => ({
        items: this.listings.get(slot)?.items ?? null,
        failure: error instanceof Error ? error.message : String(error),
        loading: false
      })
    );
    if (this.requests[slot] === request) {
      this.listings.set(slot, listing);
    }
  }

  private fetch(project: string, tab: ListTab): Promise<Ticket[] | PullRequest[]> {
    return tab === 'tickets' ? this.backend.tickets(project) : this.backend.pullRequests(project);
  }
}

function key(project: string, tab: ListTab): string {
  return `${tab}:${project}`;
}
