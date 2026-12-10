const SEPARATORS = /[\\/]+$/;

export function shortenPath(path: string, home: string | null): string {
  if (home === null) return path;
  const trimmedPath = path.replace(SEPARATORS, '');
  const trimmedHome = home.replace(SEPARATORS, '');
  if (trimmedPath === trimmedHome) return '~';
  const rest = trimmedPath.slice(trimmedHome.length);
  return trimmedPath.startsWith(trimmedHome) && /^[\\/]/.test(rest) ? `~${rest}` : path;
}

export function normalized(path: string): string {
  const slashed = path.replace(/\\/g, '/').replace(/\/+$/, '');
  return /^[a-zA-Z]:/.test(slashed) ? slashed[0].toUpperCase() + slashed.slice(1) : slashed;
}

export function samePath(first: string, second: string): boolean {
  return normalized(first) === normalized(second);
}

export function folderName(path: string): string {
  return normalized(path).split('/').at(-1) || path;
}
