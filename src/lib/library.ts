import type { GameView, Store } from '../api';
import { storeName } from './format';

/** What the Library shows: every game, a list, or one launcher. */
export type Launcher = 'all' | 'installed' | 'favorites' | Store;

/** The order of the launcher tags. "Added by you" and "Not installed" come last. */
const ORDER: Store[] = ['steam', 'epic', 'gog', 'ea', 'ubisoft', 'battlenet', 'xbox', 'other', 'manual', 'savesonly'];

export function launcherCounts(games: GameView[]): { value: Launcher; label: string; count: number }[] {
  const out: { value: Launcher; label: string; count: number }[] = [{ value: 'all', label: 'All games', count: games.length }];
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
  const shown = (g: GameView) => launcher === 'all' || (launcher === 'installed' ? g.installed : launcher === 'favorites' ? g.favorite : g.store === launcher);
  const list = games.filter((g) => shown(g) && (!q || g.title.toLowerCase().includes(q)));
  return [...list.filter((g) => g.favorite), ...list.filter((g) => !g.favorite)];
}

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

/** What the bell lists: games waiting for an answer, a backup, or a restore. */
export function notifications(games: GameView[], cleared: ClearedNotices = {}) {
  const shown = games.filter((g) => cleared[g.key] !== noticeFor(g));
  const review = shown.filter((g) => g.status === 'needsReview');
  const backup = shown.filter((g) => g.status === 'changed' || g.status === 'neverBackedUp');
  const restore = shown.filter((g) => g.status === 'restorable');
  return { review, backup, restore, count: review.length + backup.length + restore.length };
}

export type SortBy = 'recent' | 'name' | 'played' | 'size';

export const SORTS: { value: SortBy; label: string }[] = [
  { value: 'recent', label: 'Recently played' },
  { value: 'name', label: 'Name' },
  { value: 'played', label: 'Most played' },
  { value: 'size', label: 'Largest saves' },
];

export const toSortBy = (v: string | null): SortBy => SORTS.find((s) => s.value === v)?.value ?? 'name';

const byName = new Intl.Collator(undefined, { sensitivity: 'base', numeric: true });
const time = (t: string | null) => (t ? new Date(t).getTime() : 0);

/** When a game was last used: played, or its saves changed. 0: never seen. */
export const lastUsed = (g: GameView) => Math.max(time(g.lastPlayed), time(g.lastModified));

const VALUE: Record<SortBy, (g: GameView) => number> = {
  recent: lastUsed,
  name: () => 0,
  played: (g) => g.playtimeSecs,
  size: (g) => g.size,
};

/** A sorted copy. Games without a value come last, by name. */
export function sortGames(games: GameView[], by: SortBy): GameView[] {
  const value = VALUE[by];
  return [...games].sort((a, b) => value(b) - value(a) || byName.compare(a.title, b.title));
}

/**
 * The new list, with every game that didn't change as the same object it was before: only the
 * covers of games that did change are drawn again.
 */
export function keepUnchanged(before: GameView[], now: GameView[]): GameView[] {
  const old = new Map(before.map((g) => [g.key, g]));
  return now.map((g) => {
    const was = old.get(g.key);
    return was && JSON.stringify(was) === JSON.stringify(g) ? was : g;
  });
}
