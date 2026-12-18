import { describe, expect, it } from 'vitest';
import type { GameView } from '../api';
import { filterGames, launcherCounts, notifications } from './library';

const g = (title: string, store: GameView['store'], status: GameView['status']) => ({ key: title, title, store, status }) as GameView;
const GAMES = [
  g('Hades', 'epic', 'protected'),
  g('Celeste', 'steam', 'changed'),
  g('Elden Ring', 'steam', 'needsReview'),
  g('Signal Drift', 'manual', 'neverBackedUp'),
  g('Old Game', 'savesonly', 'restorable'),
];

describe('launcherCounts', () => {
  it('lists all games first, then launchers that have games', () => {
    expect(launcherCounts(GAMES).map((l) => [l.value, l.label, l.count])).toEqual([
      ['all', 'All games', 5],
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
