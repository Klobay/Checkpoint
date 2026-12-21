import { describe, expect, it } from 'vitest';
import type { GameView } from '../api';
import { clearedNotices, filterGames, hasLauncher, launcherCounts, notifications } from './library';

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
