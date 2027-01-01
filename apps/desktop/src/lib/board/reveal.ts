import type { Attachment } from 'svelte/attachments';

export function reveal(shown: boolean): Attachment<HTMLElement> {
  return (node) => {
    if (shown) node.scrollIntoView({ block: 'nearest' });
  };
}
