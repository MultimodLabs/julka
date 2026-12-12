const DAY = 24 * 60;

const UNITS: { unit: Intl.RelativeTimeFormatUnit; from: number; size: number }[] = [
  { unit: 'year', from: 360 * DAY, size: 365 * DAY },
  { unit: 'month', from: 30 * DAY, size: 30 * DAY },
  { unit: 'day', from: DAY, size: DAY },
  { unit: 'hour', from: 60, size: 60 },
  { unit: 'minute', from: 0, size: 1 }
];

const format = new Intl.RelativeTimeFormat('en', { numeric: 'auto' });

export function ago(moment: string, now: Date): string {
  const minutes = Math.max(0, Math.round((now.getTime() - new Date(moment).getTime()) / 60_000));
  const { unit, size } = UNITS.find(({ from }) => minutes >= from) ?? UNITS[UNITS.length - 1];
  return format.format(-Math.max(unit === 'minute' ? 0 : 1, Math.floor(minutes / size)), unit);
}
