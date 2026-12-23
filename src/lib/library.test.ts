import { describe, expect, it } from 'vitest';
import type { GameView } from '../api';
import { clearedNotices, filterGames, hasLauncher, keepUnchanged, launcherCounts, notifications, sortGames, toSortBy } from './library';

const g = (title: string, store: GameView['store'], status: GameView['status']) =>
  ({ key: title, title, store, status, installed: store !== 'savesonly' }) as GameView;
const GAMES = [
  g('Hades', 'epic', 'protected'),
  g('Celeste', 'steam', 'changed'),
  g('Elden Ring', 'steam', 'needsReview'),
  g('Signal Drift', 'manual', 'neverBackedUp'),
  g('Old Game', 'savesonly', 'restorable'),
];

describe('launcherCounts', () => {
  it('lists all games first, then installed ones, then launchers that have games', () => {
    expect(launcherCounts(GAMES).map((l) => [l.value, l.label, l.count])).toEqual([
      ['all', 'All games', 5],
      ['installed', 'Installed', 4],
      ['steam', 'Steam', 2],
      ['epic', 'Epic Games', 1],
      ['manual', 'Added by you', 1],
      ['savesonly', 'Not installed', 1],
    ]);
  });
});

describe('filterGames', () => {
  it('filters by launcher and by title', () => {
    expect(filterGames(GAMES, 'steam', '').map((x) => x.title)).toEqual(['Celeste', 'Elden Ring']);
    expect(filterGames(GAMES, 'all', 'ELD').map((x) => x.title)).toEqual(['Elden Ring']);
    expect(filterGames(GAMES, 'steam', 'hades')).toEqual([]);
  });
  it('shows only installed games', () => {
    expect(filterGames(GAMES, 'installed', '').map((x) => x.title)).toEqual(['Hades', 'Celeste', 'Elden Ring', 'Signal Drift']);
    expect(filterGames(GAMES, 'installed', 'old')).toEqual([]);
  });
});

describe('notifications', () => {
  it('groups games that need attention', () => {
    const n = notifications(GAMES);
    expect(n.review.map((x) => x.title)).toEqual(['Elden Ring']);
    expect(n.backup.map((x) => x.title)).toEqual(['Celeste', 'Signal Drift']);
    expect(n.restore.map((x) => x.title)).toEqual(['Old Game']);
    expect(n.count).toBe(4);
  });
});

describe('clearing notifications', () => {
  const at = (title: string, status: GameView['status'], lastModified: string) => ({ key: title, title, store: 'steam', status, lastModified }) as GameView;

  it('hides every notice that was showing when cleared', () => {
    const games = [at('Celeste', 'changed', '2026-12-10T10:00:00Z'), at('Hades', 'neverBackedUp', '2026-12-05T10:00:00Z')];
    expect(notifications(games, clearedNotices(games)).count).toBe(0);
  });

  it('shows a cleared game again once its saves change', () => {
    const cleared = clearedNotices([at('Celeste', 'changed', '2026-12-10T10:00:00Z')]);
    expect(notifications([at('Celeste', 'changed', '2026-12-11T10:00:00Z')], cleared).backup.map((x) => x.title)).toEqual(['Celeste']);
  });

  it('shows a cleared game again when it needs something different', () => {
    const cleared = clearedNotices([at('Celeste', 'changed', '2026-12-10T10:00:00Z')]);
    expect(notifications([at('Celeste', 'needsReview', '2026-12-10T10:00:00Z')], cleared).review.map((x) => x.title)).toEqual(['Celeste']);
  });

  it('only remembers games that had a notice', () => {
    expect(Object.keys(clearedNotices([at('Celeste', 'protected', '2026-12-10T10:00:00Z'), at('Hades', 'changed', '2026-12-03T10:00:00Z')]))).toEqual([
      'Hades',
    ]);
  });
});

describe('hasLauncher', () => {
  it('keeps Installed, which no game has as its store', () => {
    expect(hasLauncher(GAMES, 'installed')).toBe(true);
    expect(hasLauncher(GAMES, 'all')).toBe(true);
    expect(hasLauncher(GAMES, 'steam')).toBe(true);
  });
  it('drops a launcher with no games left', () => {
    expect(hasLauncher(GAMES, 'gog')).toBe(false);
    expect(hasLauncher([], 'installed')).toBe(false);
  });
});

describe('favorites', () => {
  const pinned = GAMES.map((x) => (x.title === 'Elden Ring' ? { ...x, favorite: true } : x));
  it('come first in every list', () => {
    expect(filterGames(pinned, 'steam', '').map((x) => x.title)).toEqual(['Elden Ring', 'Celeste']);
    expect(filterGames(pinned, 'all', '')[0].title).toBe('Elden Ring');
  });
  it('have a filter but no tag in the top row', () => {
    expect(launcherCounts(pinned).some((l) => l.value === 'favorites')).toBe(false);
    expect(filterGames(pinned, 'favorites', '').map((x) => x.title)).toEqual(['Elden Ring']);
    expect(launcherCounts(GAMES).some((l) => l.value === 'favorites')).toBe(false);
  });
  it('stay reachable from the sidebar with none pinned', () => {
    expect(hasLauncher(GAMES, 'favorites')).toBe(true);
  });
});

describe('sortGames', () => {
  const s = (title: string, o: Partial<GameView> = {}) =>
    ({ key: title, title, store: 'steam', installed: true, lastPlayed: null, lastModified: null, playtimeSecs: 0, size: 0, favorite: false, ...o }) as GameView;
  const games = [
    s('Portal 10', { size: 5, playtimeSecs: 60 }),
    s('hades', { lastModified: '2026-12-20T10:00:00Z', playtimeSecs: 900 }),
    s('Celeste', { lastPlayed: '2026-12-21T10:00:00Z', lastModified: '2026-12-01T10:00:00Z', size: 9 }),
    s('Portal 2'),
    s('Abzu'),
  ];
  const titles = (l: GameView[]) => l.map((x) => x.title);

  it('puts games without a value last, by name', () => {
    expect(titles(sortGames(games, 'recent'))).toEqual(['Celeste', 'hades', 'Abzu', 'Portal 2', 'Portal 10']);
    expect(titles(sortGames(games, 'played'))).toEqual(['hades', 'Portal 10', 'Abzu', 'Celeste', 'Portal 2']);
    expect(titles(sortGames(games, 'size'))).toEqual(['Celeste', 'Portal 10', 'Abzu', 'hades', 'Portal 2']);
  });
  it('sorts names as people do: no letter case, numbers by value', () => {
    expect(titles(sortGames(games, 'name'))).toEqual(['Abzu', 'Celeste', 'hades', 'Portal 2', 'Portal 10']);
  });
  it('leaves the list it was given alone, and favorites still come first', () => {
    const before = titles(games);
    const sorted = sortGames(
      games.map((g) => (g.title === 'Portal 2' ? { ...g, favorite: true } : g)),
      'recent',
    );
    expect(titles(games)).toEqual(before);
    expect(titles(filterGames(sorted, 'all', ''))).toEqual(['Portal 2', 'Celeste', 'hades', 'Abzu', 'Portal 10']);
  });
  it('falls back to the name for a choice it does not know', () => {
    expect(toSortBy('size')).toBe('size');
    expect(toSortBy('nonsense')).toBe('name');
    expect(toSortBy(null)).toBe('name');
  });
});

describe('keepUnchanged', () => {
  it('keeps the objects of games that stayed the same, in the new order', () => {
    const [a, b] = [g('A', 'steam', 'protected'), g('B', 'steam', 'protected')];
    const next = keepUnchanged([a, b], [{ ...b, running: true }, { ...a }, g('C', 'epic', 'changed')]);
    expect(next.map((x) => x.key)).toEqual(['B', 'A', 'C']);
    expect(next[0]).not.toBe(b);
    expect(next[0].running).toBe(true);
    expect(next[1]).toBe(a);
  });
});
