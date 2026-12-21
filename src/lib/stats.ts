import type { GameView, Playtime } from '../api';

export interface DayBar {
  date: Date;
  label: string;
  seconds: number;
}

export interface GameShare {
  key: string;
  title: string;
  seconds: number;
  sessions: number;
  lastPlayed: string | null;
}

export interface RecentSession {
  key: string;
  title: string;
  start: string;
  seconds: number;
}

export interface Stats {
  totalSeconds: number;
  weekSeconds: number;
  sessions: number;
  gamesPlayed: number;
  days: DayBar[];
  top: GameShare[];
  recent: RecentSession[];
}

const dayStart = (now: number, back: number) => {
  const d = new Date(now);
  return new Date(d.getFullYear(), d.getMonth(), d.getDate() - back).getTime();
};

const overlap = (start: number, end: number, from: number, to: number) => Math.max(0, Math.min(end, to) - Math.max(start, from));

export function computeStats(p: Playtime, games: GameView[], now = Date.now()): Stats {
  const title = (key: string) => games.find((g) => g.key === key)?.title ?? key;
  const bounds = Array.from({ length: 7 }, (_, i) => ({ from: dayStart(now, 6 - i), to: dayStart(now, 5 - i) }));
  const days: DayBar[] = bounds.map(({ from }) => {
    const date = new Date(from);
    return { date, label: date.toLocaleDateString(undefined, { weekday: 'short' }), seconds: 0 };
  });
  const weekStart = bounds[0].from;
  let weekSeconds = 0;
  for (const s of p.sessions) {
    const start = Date.parse(s.start);
    const end = Date.parse(s.end);
    if (end <= weekStart) continue;
    bounds.forEach(({ from, to }, i) => {
      const ms = overlap(start, end, from, to);
      days[i].seconds += Math.round(ms / 1000);
      weekSeconds += ms / 1000;
    });
  }
  const entries = Object.entries(p.games);
  const top = entries
    .map(([key, g]) => ({ key, title: title(key), seconds: g.seconds, sessions: g.sessions, lastPlayed: g.lastPlayed }))
    .filter((g) => g.seconds > 0)
    .sort((a, b) => b.seconds - a.seconds || a.title.localeCompare(b.title));
  return {
    totalSeconds: entries.reduce((n, [, g]) => n + g.seconds, 0),
    weekSeconds: Math.round(weekSeconds),
    sessions: entries.reduce((n, [, g]) => n + g.sessions, 0),
    gamesPlayed: top.length,
    days,
    top,
    recent: p.sessions.slice(0, 8).map((s) => ({
      key: s.key,
      title: title(s.key),
      start: s.start,
      seconds: Math.max(0, Math.round((Date.parse(s.end) - Date.parse(s.start)) / 1000)),
    })),
  };
}

export function formatPlaytime(seconds: number): string {
  const mins = Math.round(seconds / 60);
  if (mins < 1) return seconds > 0 ? 'Under a minute' : '0m';
  const h = Math.floor(mins / 60);
  const m = mins % 60;
  if (!h) return `${m}m`;
  return m ? `${h}h ${m}m` : `${h}h`;
}
