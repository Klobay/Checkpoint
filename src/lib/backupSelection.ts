import type { GameView } from '../api';

/** Saves are on disk and Checkpoint isn't waiting for the user to place them. */
export function canBackUp(g: GameView): boolean {
  return g.status === 'protected' || g.status === 'changed' || g.status === 'neverBackedUp';
}

export function needsBackup(g: GameView): boolean {
  return g.status === 'changed' || g.status === 'neverBackedUp';
}

/** What the page starts with: the games that have something new to keep. */
export function initialSelection(games: GameView[]): Set<string> {
  return new Set(games.filter(needsBackup).map((g) => g.key));
}

/** "Select all shown": tick every pickable game shown, or clear them if all are ticked. */
export function toggleShown(selected: Set<string>, shown: GameView[]): Set<string> {
  const pickable = shown.filter(canBackUp);
  const out = new Set(selected);
  const allOn = pickable.length > 0 && pickable.every((g) => selected.has(g.key));
  for (const g of pickable) {
    if (allOn) out.delete(g.key);
    else out.add(g.key);
  }
  return out;
}

export function selectionState(selected: Set<string>, shown: GameView[]): 'all' | 'some' | 'none' {
  const pickable = shown.filter(canBackUp);
  const on = pickable.filter((g) => selected.has(g.key)).length;
  if (on === 0) return 'none';
  return on === pickable.length ? 'all' : 'some';
}

/** The games a backup would run for, in library order, and their size on disk. */
export function summarize(games: GameView[], selected: Set<string>): { keys: string[]; bytes: number } {
  const picked = games.filter((g) => selected.has(g.key) && canBackUp(g));
  return { keys: picked.map((g) => g.key), bytes: picked.reduce((n, g) => n + g.size, 0) };
}
