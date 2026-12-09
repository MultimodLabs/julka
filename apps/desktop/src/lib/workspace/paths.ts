const SEPARATORS = /[\\/]+$/;

export function shortenPath(path: string, home: string | null): string {
  if (home === null) return path;
  const trimmedPath = path.replace(SEPARATORS, '');
  const trimmedHome = home.replace(SEPARATORS, '');
  if (trimmedPath === trimmedHome) return '~';
  const rest = trimmedPath.slice(trimmedHome.length);
  return trimmedPath.startsWith(trimmedHome) && /^[\\/]/.test(rest) ? `~${rest}` : path;
}
