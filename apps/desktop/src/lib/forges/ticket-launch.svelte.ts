import type { Ticket, Worktree } from '#lib/bindings.js';
import type { TicketWorktrees } from '#lib/backend/backend.js';

const FALLBACK_BASE = 'main';

type Started = { draft: string };
type Start = (project: string, worktree: Worktree) => Promise<Started>;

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
    private readonly start: Start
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
      this.opened ??= await this.worktrees.open(project, ticket.number, this.base, this.branch);
      const session = await this.start(project, this.opened);
      session.draft = message(ticket);
      this.ticket = null;
      this.opened = null;
    } catch (error) {
      this.failure = error instanceof Error ? error.message : String(error);
    } finally {
      this.opening = false;
    }
  }

  cancel(): void {
    if (this.opening) return;
    this.ticket = null;
    this.opened = null;
    this.failure = null;
  }
}

function message(ticket: Ticket): string {
  return `Work on ticket #${ticket.number}: ${ticket.title}\n${ticket.url}`;
}
