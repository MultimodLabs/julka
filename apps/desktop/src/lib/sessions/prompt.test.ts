import { describe, expect, it } from 'vitest';
import { linesOf, readPrompt } from './prompt.js';

describe('prompt reading', () => {
  it('keeps a plain prompt as it is', () => {
    expect(readPrompt('Fix the build')).toEqual({
      interrupted: false,
      text: 'Fix the build',
      pastes: []
    });
  });

  it('notes that the previous answer was interrupted', () => {
    expect(readPrompt('[Request interrupted by user]tas testé ?')).toEqual({
      interrupted: true,
      text: 'tas testé ?',
      pastes: []
    });
    expect(readPrompt('[Request interrupted by user for tool use]')).toEqual({
      interrupted: true,
      text: '',
      pastes: []
    });
  });

  it('takes pasted content out of the prompt', () => {
    const raw =
      'regarde ça\n\n<pasted_content id="b8d1">\nServer exited\nNode.js v26\n</pasted_content id="b8d1">\nmerci';

    expect(readPrompt(raw)).toEqual({
      interrupted: false,
      text: 'regarde ça\n\nmerci',
      pastes: [{ content: 'Server exited\nNode.js v26', lines: 2 }]
    });
  });

  it('reads several pastes, with or without an id', () => {
    const raw =
      '<pasted_content>\none\n</pasted_content>\n<pasted_content id="a4d7">\ntwo\n</pasted_content id="a4d7">';

    expect(readPrompt(raw).pastes.map((paste) => paste.content)).toEqual(['one', 'two']);
    expect(readPrompt(raw).text).toBe('');
  });

  it('leaves a paste that never ends in the text', () => {
    expect(readPrompt('<pasted_content id="x">\nhalf').text).toBe('<pasted_content id="x">\nhalf');
  });

  it('ends a paste only at its own closing tag', () => {
    const raw =
      '<pasted_content id="a">\ncode: "</pasted_content>" end\n</pasted_content id="a">\nmerci';

    expect(readPrompt(raw)).toEqual({
      interrupted: false,
      text: 'merci',
      pastes: [{ content: 'code: "</pasted_content>" end', lines: 1 }]
    });
  });

  it('reads pastes with Windows line endings', () => {
    expect(
      readPrompt('<pasted_content id="a">\r\nx\r\ny\r\n</pasted_content id="a">').pastes
    ).toEqual([{ content: 'x\r\ny', lines: 2 }]);
  });

  it('keeps the spacing of a prompt that has nothing to take out', () => {
    expect(readPrompt('  indented\n\n\n\nstep 2').text).toBe('  indented\n\n\n\nstep 2');
  });

  it('recognizes only the interruption markers, even after blank lines', () => {
    expect(readPrompt('\n[Request interrupted for tool use]ok')).toEqual({
      interrupted: true,
      text: 'ok',
      pastes: []
    });
    expect(readPrompt('[Request interrupted by the cat]').interrupted).toBe(false);
  });

  it('counts the lines of a paste', () => {
    const [empty, one, two] = readPrompt(
      '<pasted_content>\n</pasted_content><pasted_content>one</pasted_content><pasted_content>a\nb</pasted_content>'
    ).pastes;

    expect([empty, one, two].map(linesOf)).toEqual(['empty', '1 line', '2 lines']);
  });
});
