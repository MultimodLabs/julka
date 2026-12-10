import { describe, expect, it } from 'vitest';
import { toolInputCode, toolOutputText, toolSummary } from './tools.js';

describe('tool summary', () => {
  it.each([
    ['Bash', { command: 'cargo test', description: 'Run tests' }, 'cargo test'],
    ['Write', { file_path: '/repo/a.txt', content: 'x' }, '/repo/a.txt'],
    ['Glob', { pattern: '**/*.rs' }, '**/*.rs'],
    ['WebFetch', { url: 'https://example.com', prompt: 'read' }, 'https://example.com'],
    ['Task', { description: 'Review the diff' }, 'Review the diff']
  ])('sums up %s by what it acts on', (name, input, summary) => {
    expect(toolSummary(input)).toBe(summary);
  });

  it('says nothing when the input has nothing to show', () => {
    expect(toolSummary({ count: 3 })).toBe('');
    expect(toolSummary(null)).toBe('');
    expect(toolSummary('raw')).toBe('');
  });

  it('shows a shell command as bash, anything else as JSON', () => {
    expect(toolInputCode({ command: 'pnpm test', description: 'Run the tests' })).toEqual({
      code: 'pnpm test',
      lang: 'bash'
    });
    expect(toolInputCode({ file_path: '/repo/a.ts' })).toEqual({
      code: '{\n  "file_path": "/repo/a.ts"\n}',
      lang: 'json'
    });
  });
});

describe('tool input without a value', () => {
  it('shows nothing instead of failing', () => {
    expect(toolInputCode(undefined)).toEqual({ code: '', lang: 'json' });
  });
});

describe('tool output', () => {
  it('drops the code fence the agent wraps around an output', () => {
    expect(toolOutputText('```\nExit code 1\nls: no such file\n```')).toBe(
      'Exit code 1\nls: no such file'
    );
  });

  it('keeps an output without a fence as it is', () => {
    expect(toolOutputText('a.ts\nb.ts')).toBe('a.ts\nb.ts');
  });

  it('keeps fences that are only part of the output', () => {
    const output = 'Done.\n```\ncode\n```';
    expect(toolOutputText(output)).toBe(output);
  });
});
