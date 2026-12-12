import { SvelteMap } from 'svelte/reactivity';
import type { PullRequest, Ticket, TicketWork } from '#lib/bindings.js';
import type { ForgeLists, TicketWorkSource } from '#lib/backend/backend.js';
import { ticketStatus, type TicketStatus } from './ticket-status.js';

export type List = 'tickets' | 'pullRequests';

export type Listing<T> = { items: T[] | null; failure: string | null; loading: boolean };

const EMPTY = { items: null, failure: null, loading: false };

type Slots<T> = SvelteMap<string, Listing<T>>;

export class ProjectLists {
  private readonly tickets: Slots<Ticket> = new SvelteMap();
  private readonly pullRequests: Slots<PullRequest> = new SvelteMap();
  private readonly work = new SvelteMap<string, TicketWork[]>();
  private readonly reviews = new SvelteMap<string, PullRequest[]>();
  private readonly requests: Record<string, number> = {};

  constructor(
    private readonly backend: ForgeLists,
    private readonly workSource: TicketWorkSource
  ) {}

  ticketsOf(project: string): Listing<Ticket> {
    return this.tickets.get(project) ?? EMPTY;
  }

  pullRequestsOf(project: string): Listing<PullRequest> {
    return this.pullRequests.get(project) ?? EMPTY;
  }

  workOf(project: string): TicketWork[] {
    return this.work.get(project) ?? [];
  }

  statusOf(project: string, ticket: Ticket): TicketStatus {
    return ticketStatus(
      ticket,
      this.work.get(project) ?? [],
      this.reviews.get(project) ?? this.pullRequestsOf(project).items ?? []
    );
  }

  async reloadWork(project: string): Promise<void> {
    const work = await this.latest(`work:${project}`, () => this.workSource.work(project));
    if (work) this.work.set(project, work);
  }

  private async reloadReviews(project: string): Promise<void> {
    const reviews = await this.latest(`reviews:${project}`, () =>
      this.backend.pullRequests(project)
    );
    if (reviews) this.reviews.set(project, reviews);
  }

  private async latest<T>(slot: string, fetch: () => Promise<T>): Promise<T | null> {
    const request = (this.requests[slot] ?? 0) + 1;
    this.requests[slot] = request;
    const answer = await fetch().catch(() => null);
    return this.requests[slot] === request ? answer : null;
  }

  show(project: string, list: List): Promise<void> {
    return this.load(project, list);
  }

  private async load(project: string, list: List): Promise<void> {
    if (list === 'tickets') {
      await Promise.all([
        this.refill(this.tickets, project, list, () => this.backend.tickets(project)),
        this.reloadReviews(project),
        this.reloadWork(project)
      ]);
    } else {
      await this.refill(this.pullRequests, project, list, () => this.backend.pullRequests(project));
    }
  }

  private async refill<T>(
    slots: Slots<T>,
    project: string,
    list: List,
    fetch: () => Promise<T[]>
  ): Promise<void> {
    const slot = key(project, list);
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

function key(project: string, list: List): string {
  return `${list}:${project}`;
}
