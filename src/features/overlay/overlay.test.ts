import { describe, expect, it } from 'vitest';
import type { GameView } from '../../api';
import { formatElapsed, nowPlaying, quickLaunch } from './overlay';

const g = (title: string, o: Partial<GameView> = {}) =>
  ({ key: title, title, running: false, playingSince: null, lastPlayed: null, lastModified: null, launch: 'url', ...o }) as GameView;

describe('formatElapsed', () => {
  it('shows minutes and seconds, then hours', () => {
    expect(formatElapsed(0)).toBe('0:00');
    expect(formatElapsed(65_000)).toBe('1:05');
    expect(formatElapsed(3_725_000)).toBe('1:02:05');
    expect(formatElapsed(-5)).toBe('0:00');
  });
});

describe('nowPlaying', () => {
  it('is the game started last', () => {
    const games = [g('A', { running: true, playingSince: '2026-01-01T10:00:00Z' }), g('B', { running: true, playingSince: '2026-01-01T11:00:00Z' }), g('C')];
    expect(nowPlaying(games)?.key).toBe('B');
  });
  it('is nothing when no game runs', () => {
    expect(nowPlaying([g('A')])).toBeNull();
  });
});

describe('quickLaunch', () => {
  it('lists playable games, most recently used first, without the one running', () => {
    const games = [
      g('Old', { lastPlayed: '2026-01-01T00:00:00Z' }),
      g('New', { lastModified: '2026-03-01T00:00:00Z' }),
      g('Running', { running: true, lastPlayed: '2026-04-01T00:00:00Z' }),
      g('Saves only', { launch: null, lastPlayed: '2026-05-01T00:00:00Z' }),
    ];
    expect(quickLaunch(games, 'Running').map((x) => x.key)).toEqual(['New', 'Old']);
    expect(quickLaunch(games, null, 1).map((x) => x.key)).toEqual(['Running']);
  });
});
