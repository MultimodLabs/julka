import type { Ticket, TicketWork, Worktree } from '#lib/bindings.js';
import type { TicketWorktrees } from '#lib/backend/backend.js';
import type { TicketStatus } from './ticket-status.js';

const FALLBACK_BASE = 'main';

type Started = { draft: string };
type Start = (project: string, worktree: Worktree) => Promise<Started | null>;
type Opened = (project: string) => unknown;

export class TicketLaunch {
  ticket = $state<Ticket | null>(null);
  base = $state('');
  branch = $state('');
  opening = $state(false);
  failure = $state<string | null>(null);
  private project = '';
  private opened: Worktree | null = null;
  private plans = 0;

  constructor(
    private readonly worktrees: TicketWorktrees,
    private readonly start: Start,
    private readonly afterOpen: Opened
  ) {}

  async prepare(project: string, ticket: Ticket): Promise<void> {
    const plan = ++this.plans;
    const planned = await this.worktrees.plan(project, ticket);
    if (plan !== this.plans) return;
    this.project = project;
    this.ticket = ticket;
    this.base = planned.base ?? FALLBACK_BASE;
    this.branch = planned.branch;
    this.opened = null;
    this.failure = null;
  }

  async launch(): Promise<void> {
    const ticket = this.ticket;
    if (ticket === null || this.opening) return;
    const project = this.project;
    this.opening = true;
    this.failure = null;
    try {
      this.opened ??= await this.worktrees.open(project, ticket, this.base, this.branch);
      await this.startOn(project, ticket, this.opened);
      this.ticket = null;
      this.opened = null;
    } catch (error) {
      this.failure = error instanceof Error ? error.message : String(error);
    } finally {
      this.opening = false;
    }
  }

  act(project: string, ticket: Ticket, status: TicketStatus): Promise<void> {
    return status.kind === 'new'
      ? this.prepare(project, ticket)
      : this.resume(project, ticket, status.work);
  }

  async resume(project: string, ticket: Ticket, work: TicketWork): Promise<void> {
    if (this.opening) return;
    this.plans++;
    this.opening = true;
    try {
      const plan = await this.worktrees.plan(project, ticket);
      const base = plan.base ?? FALLBACK_BASE;
      const worktree = await this.worktrees.open(project, ticket, base, work.branch);
      await this.startOn(project, ticket, worktree);
    } finally {
      this.opening = false;
    }
  }

  private async startOn(project: string, ticket: Ticket, worktree: Worktree): Promise<void> {
    const session = await this.start(project, worktree);
    if (session !== null) session.draft = message(ticket);
    void this.afterOpen(project);
  }

  cancel(): void {
    if (this.opening) return;
    this.ticket = null;
    this.opened = null;
    this.failure = null;
  }
}

function message(ticket: Ticket): string {
  return `${ticketPrompt(ticket.number)} ${ticket.title}\n${ticket.url}`;
}

export function ticketPrompt(number: number): string {
  return `Work on ticket #${number}:`;
}
