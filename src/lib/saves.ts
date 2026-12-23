import type { BackupEntry, SaveView, Store } from '../api';
import { formatBytes, formatRelative, plural } from './format';

/** "Updated 2 h ago · 3 backups · 1.2 MB" */
export function saveMeta(s: SaveView, now = Date.now()): string {
  if (!s.updated) return 'No files yet';
  return `Updated ${formatRelative(s.updated, now)} · ${plural(s.versions, 'backup')} · ${formatBytes(s.size)}`;
}

const KIND: Record<BackupEntry['kind'], string | null> = {
  manual: null,
  scheduled: 'Automatic',
  safety: 'Before restore',
  imported: 'Imported',
};

/** How a backup came about, when it wasn't made by hand. */
export const backupKind = (b: Pick<BackupEntry, 'kind' | 'whilePlaying'>) => (b.whilePlaying ? 'While playing' : KIND[b.kind]);

/** Body of the switch confirmation. */
export function switchMessage(game: { title: string; store: Store; steamCloud: boolean; ownCloud: boolean }, from: string, to: string): string {
  let m = `Your progress in ${from} is kept, then the game's save folder is set to ${to} exactly as it was. ` + `Close ${game.title} before switching.`;
  if (game.steamCloud) {
    m += ' If you also play on another PC or Steam Deck, let it sync first. ' + 'If Steam asks which files to keep, choose the ones on this PC.';
  }
  if (game.ownCloud) {
    m +=
      ` ${game.title} also keeps saves in its own cloud, which can put back the save you're leaving. ` +
      'Turn off cloud saves in the game first. Checkpoint warns you if it happens.';
  }
  return m;
}
