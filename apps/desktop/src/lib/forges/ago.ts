const UNITS: [Intl.RelativeTimeFormatUnit, number][] = [
  ['year', 365 * 24 * 60],
  ['month', 30 * 24 * 60],
  ['day', 24 * 60],
  ['hour', 60],
  ['minute', 1]
];

const format = new Intl.RelativeTimeFormat('en', { numeric: 'auto' });

export function ago(moment: string, now: Date): string {
  const minutes = Math.max(0, Math.round((now.getTime() - new Date(moment).getTime()) / 60_000));
  const [unit, size] = UNITS.find(([, size]) => minutes >= size) ?? UNITS[UNITS.length - 1];
  return format.format(-Math.floor(minutes / size), unit);
}
