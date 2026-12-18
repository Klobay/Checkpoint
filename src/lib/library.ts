import type { GameView, Store } from '../api';
import { storeName } from './format';

/** A sidebar entry: every game, or one launcher. */
export type Launcher = 'all' | Store;

/** Sidebar order. "Added by you" and "Not installed" come last. */
const ORDER: Store[] = ['steam', 'epic', 'gog', 'ea', 'ubisoft', 'battlenet', 'xbox', 'other', 'manual', 'savesonly'];

export function launcherCounts(games: GameView[]): { value: Launcher; label: string; count: number }[] {
  const out: { value: Launcher; label: string; count: number }[] = [{ value: 'all', label: 'All games', count: games.length }];
  for (const s of ORDER) {
    const count = games.filter((g) => g.store === s).length;
    if (count) out.push({ value: s, label: storeName(s), count });
  }
  return out;
}

export function filterGames(games: GameView[], launcher: Launcher, query: string): GameView[] {
  const q = query.trim().toLowerCase();
  return games.filter((g) => (launcher === 'all' || g.store === launcher) && (!q || g.title.toLowerCase().includes(q)));
}

/** What the bell lists: games waiting for an answer, a backup, or a restore. */
export function notifications(games: GameView[]) {
  const review = games.filter((g) => g.status === 'needsReview');
  const backup = games.filter((g) => g.status === 'changed' || g.status === 'neverBackedUp');
  const restore = games.filter((g) => g.status === 'restorable');
  return { review, backup, restore, count: review.length + backup.length + restore.length };
}
