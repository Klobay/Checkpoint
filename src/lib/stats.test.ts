import { describe, expect, it } from 'vitest';
import type { GameView, Playtime } from '../api';
import { computeStats, formatPlaytime } from './stats';

const HOUR = 3_600_000;
const g = (key: string, title: string) => ({ key, title }) as GameView;
const at = (d: Date, h: number) => new Date(d.getFullYear(), d.getMonth(), d.getDate(), h).getTime();

describe('computeStats', () => {
  const now = new Date(2026, 11, 21, 18).getTime();
  const today = new Date(now);
  const session = (key: string, start: number, hours: number) => ({ key, start: new Date(start).toISOString(), end: new Date(start + hours * HOUR).toISOString() });
  const p: Playtime = {
    games: {
      hades: { seconds: 5 * 3600, sessions: 3, firstPlayed: null, lastPlayed: null },
      elden: { seconds: 9 * 3600, sessions: 2, firstPlayed: null, lastPlayed: null },
      old: { seconds: 0, sessions: 0, firstPlayed: null, lastPlayed: null },
    },
    sessions: [
      session('hades', at(today, 10), 2),
      session('elden', at(today, -1), 2),
      session('hades', at(today, 9) - 10 * 24 * HOUR, 3),
    ],
  };
  const s = computeStats(p, [g('hades', 'Hades'), g('elden', 'Elden Ring')], now);

  it('adds up totals', () => {
    expect(s.totalSeconds).toBe(14 * 3600);
    expect(s.sessions).toBe(5);
    expect(s.gamesPlayed).toBe(2);
  });

  it('counts only the last 7 days for the week, split at midnight', () => {
    expect(s.weekSeconds).toBe(4 * 3600);
    expect(s.days).toHaveLength(7);
    expect(s.days[6].seconds).toBe(3 * 3600);
    expect(s.days[5].seconds).toBe(3600);
  });

  it('ranks games by time played and names them', () => {
    expect(s.top.map((x) => x.title)).toEqual(['Elden Ring', 'Hades']);
    expect(s.recent[0]).toMatchObject({ title: 'Hades', seconds: 7200 });
  });
});

describe('formatPlaytime', () => {
  it('reads like a clock', () => {
    expect(formatPlaytime(0)).toBe('0m');
    expect(formatPlaytime(20)).toBe('Under a minute');
    expect(formatPlaytime(45 * 60)).toBe('45m');
    expect(formatPlaytime(2 * 3600)).toBe('2h');
    expect(formatPlaytime(12.5 * 3600)).toBe('12h 30m');
  });
});
