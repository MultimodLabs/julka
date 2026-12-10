import type { Backend } from '#lib/backend/backend.js';
import type { PastSession, SessionChange, SessionId, SessionOrder } from '#lib/bindings.js';
import {
  applyChange,
  emptyConversation,
  withAnswer,
  withPrompt,
  withRetry,
  withoutEntry
} from './conversation.js';
import { statusOf } from './status.js';
import { Unfolded } from './unfolded.svelte.js';

const DENIAL_MESSAGE = 'Denied from Julka';

export class Session {
  conversation = $state.raw(emptyConversation);
  failure = $state<string | null>(null);
  draft = $state('');
  readonly unfolded = new Unfolded();
  sending = $state(false);
  private acted = $state(false);
  readonly status = $derived(statusOf(this.conversation));

  constructor(
    readonly id: SessionId,
    readonly workingDir: string,
    private readonly backend: Backend,
    private readonly resumed: PastSession | null = null,
    readonly project: string = workingDir
  ) {}

  get title(): string {
    return this.resumed?.title ?? this.firstPrompt() ?? 'New session';
  }

  get resumedId(): string | null {
    return this.resumed?.id ?? null;
  }

  get agentSessionId(): string | null {
    return this.conversation.agentSessionId ?? this.resumed?.id ?? null;
  }

  get touched(): boolean {
    return this.acted || this.draft.trim() !== '';
  }

  runs(agentSessionId: string): boolean {
    return (
      this.conversation.agentSessionId === agentSessionId || this.resumed?.id === agentSessionId
    );
  }

  private firstPrompt(): string | null {
    const prompt = this.conversation.entries.find((entry) => entry.kind === 'prompt');
    return prompt?.kind === 'prompt' && prompt.text !== '' ? prompt.text : null;
  }

  apply(change: SessionChange): void {
    this.conversation = applyChange(this.conversation, change);
  }

  async send(): Promise<void> {
    const typed = this.draft;
    const prompt = typed.trim();
    if (prompt === '' || this.sending) return;
    this.acted = true;
    this.sending = true;
    const promptId = this.conversation.nextEntryId;
    this.conversation = withPrompt(this.conversation, prompt);
    const sent = await this.order({ type: 'send_prompt', text: prompt });
    this.sending = false;
    if (!sent) {
      this.conversation = withoutEntry(this.conversation, promptId);
      return;
    }
    if (this.draft === typed) {
      this.draft = '';
    }
  }

  async allow(requestId: string): Promise<void> {
    await this.answer(requestId, 'allowed', { type: 'allow', requestId });
  }

  async deny(requestId: string): Promise<void> {
    await this.answer(requestId, 'denied', { type: 'deny', requestId, message: DENIAL_MESSAGE });
  }

  async chooseModel(model: string): Promise<void> {
    this.acted = true;
    await this.order({ type: 'choose_model', model });
  }

  stop(): Promise<boolean> {
    return this.order({ type: 'stop' });
  }

  private async answer(
    requestId: string,
    status: 'allowed' | 'denied',
    order: SessionOrder
  ): Promise<void> {
    this.acted = true;
    this.conversation = withAnswer(this.conversation, requestId, status);
    if (!(await this.order(order))) {
      this.conversation = withRetry(this.conversation, requestId);
    }
  }

  private async order(order: SessionOrder): Promise<boolean> {
    try {
      await this.backend.orderSession(this.id, order);
      this.failure = null;
      return true;
    } catch (error) {
      this.failure = error instanceof Error ? error.message : String(error);
      return false;
    }
  }
}
