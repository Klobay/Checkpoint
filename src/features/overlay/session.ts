import type { GameView } from '../../api';

const time = (s: string | null | undefined) => (s ? Date.parse(s) : 0);

export function formatElapsed(ms: number): string {
  const total = Math.max(0, Math.floor(ms / 1000));
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  const pad = (n: number) => String(n).padStart(2, '0');
  return h > 0 ? `${h}:${pad(m)}:${pad(s)}` : `${m}:${pad(s)}`;
}

export function nowPlaying(games: GameView[]): GameView | null {
  const running = games.filter((g) => g.running);
  if (!running.length) return null;
  return running.sort((a, b) => time(b.playingSince) - time(a.playingSince))[0];
}

export function quickLaunch(games: GameView[], exclude: string | null, size = 8): GameView[] {
  const used = (g: GameView) => Math.max(time(g.lastPlayed), time(g.lastModified));
  return games
    .filter((g) => g.key !== exclude && g.launch !== null)
    .sort((a, b) => used(b) - used(a) || a.title.localeCompare(b.title))
    .slice(0, size);
}
