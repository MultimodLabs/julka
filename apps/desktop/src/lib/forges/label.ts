import type { ForgeAddress } from '#lib/bindings.js';

const GITLAB_COM = 'gitlab.com';

export function forgeLabel({ forge, path }: ForgeAddress): string {
  return `${forgeName(forge)} · ${path}`;
}

function forgeName({ kind, host }: ForgeAddress['forge']): string {
  if (kind === 'github') return 'GitHub';
  return host === GITLAB_COM ? 'GitLab' : `GitLab ${host}`;
}
