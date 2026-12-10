import type { Paste } from '#lib/bindings.js';

export function linesOf(paste: Paste): string {
  if (paste.lines === 0) return 'empty';
  return paste.lines === 1 ? '1 line' : `${paste.lines} lines`;
}
