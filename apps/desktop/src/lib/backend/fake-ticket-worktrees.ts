import type { Ticket, TicketPlan, Worktree } from '#lib/bindings.js';
import type { TicketWorktrees } from './backend.js';

export class FakeTicketWorktrees implements TicketWorktrees {
  base: string | null = 'main';
  failure: string | null = null;
  opened: { project: string; ticket: number; base: string; branch: string }[] = [];
  private held: Promise<void> | null = null;

  hold(): () => void {
    let release: () => void = () => {};
    this.held = new Promise((resolve) => {
      release = resolve;
    });
    return () => release();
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
    return Promise.resolve({ path, branch, main: false });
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
