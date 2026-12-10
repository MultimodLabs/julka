import { describe, expect, it } from 'vitest';
import type { Entry } from './conversation.js';
import { feedItems, workLabel, workSummary, type ToolCall } from './feed.js';

let nextId = 0;

function text(content: string): Entry {
  return { id: ++nextId, kind: 'text', text: content };
}

function prompt(content: string): Entry {
  return { id: ++nextId, kind: 'prompt', text: content, interrupted: false, pastes: [] };
}

function tool(
  name: string,
  outcome: 'running' | 'done' | 'failed' = 'done',
  asking = false
): ToolCall {
  return {
    id: ++nextId,
    kind: 'tool',
    toolCallId: `t${nextId}`,
    name,
    input: {},
    result: outcome === 'running' ? null : { output: '', isError: outcome === 'failed' },
    permission: asking ? { requestId: `r${nextId}`, status: 'pending' } : null
  };
}

describe('feed', () => {
  it('folds the work of a turn, from its first tool call to its last, narration included', () => {
    const ask = prompt('Fix it.');
    const intro = text('Let me look.');
    const read = tool('Read');
    const found = text('Found it.');
    const edit = tool('Edit');
    const answer = text('Fixed.');

    expect(feedItems([ask, intro, read, found, edit, answer])).toEqual([
      { kind: 'entry', entry: ask },
      { kind: 'entry', entry: intro },
      { kind: 'work', id: read.id, entries: [read, found, edit] },
      { kind: 'entry', entry: answer }
    ]);
  });

  it('folds each turn on its own', () => {
    const items = feedItems([
      prompt('One.'),
      tool('Read'),
      text('Done.'),
      prompt('Two.'),
      tool('Bash'),
      tool('Edit')
    ]);

    expect(
      items.map((item) => (item.kind === 'work' ? item.entries.length : item.entry.kind))
    ).toEqual(['prompt', 1, 'text', 'prompt', 2]);
  });

  it('leaves a turn without tool calls unfolded', () => {
    const ask = prompt('Hi.');
    const reply = text('Hello.');

    expect(feedItems([ask, reply])).toEqual([
      { kind: 'entry', entry: ask },
      { kind: 'entry', entry: reply }
    ]);
  });

  it('keeps an error or a permission request out of the fold', () => {
    const read = tool('Read');
    const crash: Entry = { id: ++nextId, kind: 'notice', text: 'Crashed', tone: 'error' };
    const edit = tool('Edit');

    expect(feedItems([prompt('Go.'), read, crash, edit]).slice(1)).toEqual([
      { kind: 'work', id: read.id, entries: [read] },
      { kind: 'entry', entry: crash },
      { kind: 'work', id: edit.id, entries: [edit] }
    ]);
  });

  it('does not fold the turn the agent is still working on', () => {
    const read = tool('Read');
    const said = text('Found it.');
    const items = feedItems(
      [prompt('One.'), read, said, prompt('Two.'), tool('Bash'), text('Now…')],
      true
    );

    expect(items.map((item) => item.kind)).toEqual([
      'entry',
      'work',
      'entry',
      'entry',
      'entry',
      'entry'
    ]);
  });

  it('counts the actions of the work and the ones that failed', () => {
    expect(workSummary([tool('Read'), text('Hmm.'), tool('Bash', 'failed'), tool('Edit')])).toEqual(
      {
        actions: 3,
        failed: 1,
        running: false,
        asking: false
      }
    );
  });

  it('tells when an action still runs or waits for permission', () => {
    expect(workSummary([tool('Read'), tool('Bash', 'running', true)])).toMatchObject({
      running: true,
      asking: true
    });
  });

  it('labels the work with its actions and failures', () => {
    expect(workLabel({ actions: 1, failed: 0, running: false, asking: false })).toBe('1 action');
    expect(workLabel({ actions: 25, failed: 1, running: false, asking: false })).toBe(
      '25 actions · 1 failed'
    );
  });
});
