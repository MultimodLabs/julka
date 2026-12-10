export type Platform = 'mac' | 'other';

type KeyPress = Pick<
  KeyboardEvent,
  'key' | 'metaKey' | 'ctrlKey' | 'shiftKey' | 'altKey' | 'repeat'
>;

export function togglesSidebar(event: KeyPress, platform: Platform): boolean {
  const command = platform === 'mac' ? event.metaKey : event.ctrlKey;
  const plain = !event.shiftKey && !event.altKey && !event.repeat;
  return command && plain && event.key.toLowerCase() === 'b';
}

export function currentPlatform(): Platform {
  return navigator.userAgent.includes('Mac') ? 'mac' : 'other';
}
