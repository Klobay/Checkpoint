import type { GameView, Store } from '../api';
import { storeName } from './format';

/** A sidebar entry: every game, or one launcher. */
export type Launcher = 'all' | 'installed' | 'favorites' | Store;

/** Sidebar order. "Added by you" and "Not installed" come last. */
const ORDER: Store[] = ['steam', 'epic', 'gog', 'ea', 'ubisoft', 'battlenet', 'xbox', 'other', 'manual', 'savesonly'];

export function launcherCounts(games: GameView[]): { value: Launcher; label: string; count: number }[] {
  const out: { value: Launcher; label: string; count: number }[] = [{ value: 'all', label: 'All games', count: games.length }];
  const favorites = games.filter((g) => g.favorite).length;
  if (favorites) out.push({ value: 'favorites', label: 'Favorites', count: favorites });
  const installed = games.filter((g) => g.installed).length;
  if (installed) out.push({ value: 'installed', label: 'Installed', count: installed });
  for (const s of ORDER) {
    const count = games.filter((g) => g.store === s).length;
    if (count) out.push({ value: s, label: storeName(s), count });
  }
  return out;
}

export function hasLauncher(games: GameView[], launcher: Launcher): boolean {
  return launcher === 'favorites' || launcherCounts(games).some((l) => l.value === launcher);
}

export function filterGames(games: GameView[], launcher: Launcher, query: string): GameView[] {
  const q = query.trim().toLowerCase();
  const shown = (g: GameView) =>
    launcher === 'all' || (launcher === 'installed' ? g.installed : launcher === 'favorites' ? g.favorite : g.store === launcher);
  const list = games.filter((g) => shown(g) && (!q || g.title.toLowerCase().includes(q)));
  return [...list.filter((g) => g.favorite), ...list.filter((g) => !g.favorite)];
}

/** What the bell lists: games waiting for an answer, a backup, or a restore. */
/** Games the user cleared from the bell, each with what it needed at the time. */
export type ClearedNotices = Record<string, string>;

const NOTICE_STATUSES: GameView['status'][] = ['needsReview', 'changed', 'neverBackedUp', 'restorable'];

/** What a game's notice is about: it comes back once this changes. */
const noticeFor = (g: GameView) => `${g.status}|${g.lastModified ?? ''}`;

/** Remembers every notice showing now, so clearing hides them until their game changes. */
export function clearedNotices(games: GameView[]): ClearedNotices {
  const out: ClearedNotices = {};
  for (const g of games) if (NOTICE_STATUSES.includes(g.status)) out[g.key] = noticeFor(g);
  return out;
}

export function notifications(games: GameView[], cleared: ClearedNotices = {}) {
  const shown = games.filter((g) => cleared[g.key] !== noticeFor(g));
  const review = shown.filter((g) => g.status === 'needsReview');
  const backup = shown.filter((g) => g.status === 'changed' || g.status === 'neverBackedUp');
  const restore = shown.filter((g) => g.status === 'restorable');
  return { review, backup, restore, count: review.length + backup.length + restore.length };
}
