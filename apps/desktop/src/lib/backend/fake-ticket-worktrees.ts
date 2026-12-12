import type { Ticket, TicketPlan, TicketWork, Worktree } from '#lib/bindings.js';
import type { TicketWorktrees } from './backend.js';

export class FakeTicketWorktrees implements TicketWorktrees {
  base: string | null = 'main';
  failure: string | null = null;
  opened: { project: string; ticket: number; base: string; branch: string }[] = [];
  workFailure: string | null = null;
  private readonly progress = new Map<string, TicketWork[]>();
  private held: Promise<void> | null = null;

  hold(): () => void {
    let release: () => void = () => {};
    this.held = new Promise((resolve) => {
      release = resolve;
    });
    return () => release();
  }

  started(project: string, work: TicketWork[]): void {
    this.progress.set(project, [...work]);
  }

  async plan(_project: string, ticket: Ticket): Promise<TicketPlan> {
    const plan = { base: this.base, branch: `fix/#${ticket.number}-${slug(ticket.title)}` };
    await this.release();
    return plan;
  }

  open(project: string, ticket: Ticket, base: string, branch: string): Promise<Worktree> {
    if (this.failure !== null) return Promise.reject(new Error(this.failure));
    this.opened.push({ project, ticket: ticket.number, base, branch });
    const parent = project.slice(0, project.lastIndexOf('/'));
    const name = project.slice(project.lastIndexOf('/') + 1);
    const path = `${parent}/worktrees/${name}/${slug(branch)}`;
    const others = (this.progress.get(project) ?? []).filter(
      (each) => each.ticket !== ticket.number
    );
    this.progress.set(project, [
      ...others,
      { ticket: ticket.number, branch, title: ticket.title, worktree: path }
    ]);
    return Promise.resolve({ path, branch, main: false });
  }

  async work(project: string): Promise<TicketWork[]> {
    const failure = this.workFailure;
    const work = [...(this.progress.get(project) ?? [])];
    await this.release();
    if (failure !== null) throw new Error(failure);
    return work;
  }

  private async release(): Promise<void> {
    const held = this.held;
    this.held = null;
    if (held) await held;
  }
}

function slug(text: string): string {
  return text
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-|-$/g, '');
}
