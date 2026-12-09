import { describe, expect, it } from 'vitest';
import { toolSummary } from './tools.js';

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
});
