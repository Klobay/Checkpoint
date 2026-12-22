import type { PadCombo } from '../api';

export const PAD_COMBOS: PadCombo[] = ['view+menu', 'view+lb', 'view+rb', 'lb+rb', 'off'];

const PAD_LABELS: Record<PadCombo, string> = {
  'view+menu': 'View + Menu (Create + Options)',
  'view+lb': 'View + LB (Create + L1)',
  'view+rb': 'View + RB (Create + R1)',
  'lb+rb': 'LB + RB (L1 + R1)',
  off: 'Off',
};

export function padComboLabel(combo: PadCombo): string {
  return PAD_LABELS[combo] ?? PAD_LABELS['view+menu'];
}

const NAMED: Record<string, string> = {
  Tab: 'Tab',
  ' ': 'Space',
  PageUp: 'PageUp',
  PageDown: 'PageDown',
  Home: 'Home',
  End: 'End',
  Insert: 'Insert',
  Delete: 'Delete',
  Pause: 'Pause',
  ScrollLock: 'ScrollLock',
  '`': '`',
};

type KeyLike = Pick<KeyboardEvent, 'key' | 'code' | 'ctrlKey' | 'altKey' | 'shiftKey' | 'metaKey'>;

function keyName(e: KeyLike): string | null {
  if (/^F([1-9]|1\d|2[0-4])$/.test(e.key)) return e.key;
  if (/^Key[A-Z]$/.test(e.code)) return e.code.slice(3);
  if (/^Digit\d$/.test(e.code)) return e.code.slice(5);
  if (e.code === 'Backquote') return '`';
  return NAMED[e.key] ?? null;
}

export function shortcutFromEvent(e: KeyLike): string | null {
  const key = keyName(e);
  if (!key) return null;
  const mods = [e.ctrlKey && 'Ctrl', e.altKey && 'Alt', e.shiftKey && 'Shift', e.metaKey && 'Win'].filter(Boolean) as string[];
  const lone = /^F\d+$/.test(key) || key === 'Pause' || key === 'ScrollLock';
  if (!mods.length && !lone) return null;
  return [...mods, key].join('+');
}
