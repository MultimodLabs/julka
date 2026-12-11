import type { PullRequest, Ticket } from '#lib/bindings.js';
import type { ForgeLists } from './backend.js';

export class FakeForgeLists implements ForgeLists {
  tickets_: Ticket[] = [];
  pullRequests_: PullRequest[] = [];
  failure: string | null = null;
  asked: string[] = [];
  private held: Promise<void> | null = null;

  hold(): () => void {
    let release: () => void = () => {};
    this.held = new Promise((resolve) => {
      release = resolve;
    });
    return () => release();
  }

  tickets(project: string): Promise<Ticket[]> {
    return this.answer(project, () => [...this.tickets_]);
  }

  pullRequests(project: string): Promise<PullRequest[]> {
    return this.answer(project, () => [...this.pullRequests_]);
  }

  private async answer<T>(project: string, items: () => T): Promise<T> {
    this.asked.push(project);
    const failure = this.failure;
    const answer = items();
    const held = this.held;
    this.held = null;
    if (held) await held;
    if (failure !== null) throw new Error(failure);
    return answer;
  }
}
