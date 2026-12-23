import type { GameStatus, Store } from '../api';

const MIN = 60_000;
const HOUR = 60 * MIN;
const DAY = 24 * HOUR;

export function formatRelative(when: string | null, now = Date.now()): string {
  if (!when) return 'never';
  const d = now - new Date(when).getTime();
  if (d < MIN) return 'just now';
  if (d < HOUR) return `${Math.round(d / MIN)} min ago`;
  if (d < DAY) return `${Math.round(d / HOUR)} h ago`;
  if (d < 2 * DAY) return 'yesterday';
  if (d < 30 * DAY) return `${Math.floor(d / DAY)} days ago`;
  return formatDate(when);
}

/** For words that start a line of their own. */
export const capital = (text: string) => text.charAt(0).toUpperCase() + text.slice(1);

export function formatDate(when: string): string {
  return new Date(when).toLocaleDateString(undefined, { year: 'numeric', month: 'short', day: 'numeric' });
}

export function formatDateTime(when: string): string {
  return new Date(when).toLocaleString(undefined, {
    year: 'numeric',
    month: 'short',
    day: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
  });
}

export function formatBytes(n: number): string {
  const units = ['B', 'KB', 'MB', 'GB', 'TB'];
  let v = n;
  let i = 0;
  while (v >= 1024 && i < units.length - 1) {
    v /= 1024;
    i++;
  }
  return i === 0 ? `${n} B` : `${v.toFixed(1)} ${units[i]}`;
}

export function statusLine(g: { status: GameStatus; lastBackup: string | null }, now = Date.now()): string {
  switch (g.status) {
    case 'protected':
      return `Backed up ${formatRelative(g.lastBackup, now)}`;
    case 'changed':
      return 'Changed since backup';
    case 'neverBackedUp':
      return 'Never backed up';
    case 'restorable':
      return 'Backup ready to restore';
    case 'noSaves':
      return 'No saves found';
    case 'needsReview':
      return 'Which save is this?';
  }
}

export type Tone = 'success' | 'warning' | 'info' | 'muted' | 'danger';

export function statusTone(s: GameStatus): Tone {
  return s === 'protected' ? 'success' : s === 'changed' || s === 'neverBackedUp' || s === 'needsReview' ? 'warning' : s === 'restorable' ? 'info' : 'muted';
}

const STOP = new Set(['the', 'a', 'an', 'of']);

export function monogram(title: string): string {
  const words = title
    .split(/[\s:\-–]+/)
    .map((w) => w.replace(/[^\p{L}\p{N}]/gu, ''))
    .filter((w) => w && !STOP.has(w.toLowerCase()));
  if (words.length === 0) return '?';
  if (words.length === 1) return words[0].slice(0, 2).toUpperCase();
  return (words[0][0] + words[1][0]).toUpperCase();
}

const STORE_NAMES: Record<Store, string> = {
  steam: 'Steam',
  epic: 'Epic Games',
  gog: 'GOG',
  ea: 'EA app',
  ubisoft: 'Ubisoft Connect',
  battlenet: 'Battle.net',
  xbox: 'Xbox',
  other: 'Other',
  manual: 'Added by you',
  savesonly: 'Not installed',
};

export function storeName(s: Store): string {
  return STORE_NAMES[s];
}

export function plural(n: number, one: string, many = `${one}s`): string {
  return `${n} ${n === 1 ? one : many}`;
}
