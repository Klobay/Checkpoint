import type { SaveView, Store } from '../api';
import { formatBytes, formatRelative, plural } from './format';

/** "Updated 2 h ago · 3 versions · 1.2 MB" */
export function saveMeta(s: SaveView, now = Date.now()): string {
  if (!s.updated) return 'No files yet';
  return `Updated ${formatRelative(s.updated, now)} · ${plural(s.versions, 'version')} · ${formatBytes(s.size)}`;
}

/** Body of the switch confirmation. */
export function switchMessage(game: { title: string; store: Store; steamCloud: boolean }, from: string, to: string): string {
  const base = `Your progress in ${from} is kept, then the game's save folder is set to ${to} exactly as it was. ` + `Close ${game.title} before switching.`;
  return game.steamCloud
    ? `${base} If you also play on another PC or Steam Deck, let it sync first. ` + 'If Steam asks which files to keep, choose the ones on this PC.'
    : base;
}
