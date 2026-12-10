export type Paste = { content: string; lines: number };

export type ReadPrompt = { interrupted: boolean; text: string; pastes: Paste[] };

const INTERRUPTION = /^\s*\[Request interrupted(?: by user)?(?: for tool use)?\]/;
const PASTE =
  /<pasted_content( id="[^"]*")?>(?:\r?\n)?([\s\S]*?)(?:\r?\n)?<\/pasted_content\1>(?:\r?\n)?/g;

export function readPrompt(raw: string): ReadPrompt {
  const interrupted = INTERRUPTION.test(raw);
  const pastes: Paste[] = [];
  const kept = raw
    .replace(INTERRUPTION, '')
    .replace(PASTE, (_, _id: string | undefined, content: string) => {
      pastes.push({ content, lines: content === '' ? 0 : content.split(/\r?\n/).length });
      return '';
    });
  const text = interrupted || pastes.length > 0 ? kept.replace(/\n{3,}/g, '\n\n').trim() : raw;
  return { interrupted, text, pastes };
}

export function linesOf(paste: Paste): string {
  if (paste.lines === 0) return 'empty';
  return paste.lines === 1 ? '1 line' : `${paste.lines} lines`;
}
