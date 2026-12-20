import type { GameView } from '../api';

/** A visible button for the game's one way forward, when it has one besides Play. */
export type MainAction = 'backup' | 'restoreLatest' | 'addSaveFolder';
/** What the game page's "⋯" menu offers. */
export type MenuAction = 'backup' | 'restore' | 'addFolder' | 'changeProgram';

/**
 * The game page keeps Play (and Remove) in view; everything else is in the "⋯" menu, except
 * the action a game can't do without: restoring when it has no saves on this PC, adding the
 * folder when none were found, and backing up when there is no Play button.
 */
export function gameActions(game: Pick<GameView, 'status' | 'launch' | 'running'>): { main: MainAction | null; menu: MenuAction[] } {
  const playable = game.launch !== null || game.running;
  const canBackUp = ['protected', 'changed', 'neverBackedUp'].includes(game.status);
  const main: MainAction | null =
    game.status === 'restorable' ? 'restoreLatest' : game.status === 'noSaves' ? 'addSaveFolder' : canBackUp && !playable ? 'backup' : null;
  const menu: MenuAction[] = [];
  if (canBackUp) menu.push('backup');
  if (game.status !== 'restorable') menu.push('restore');
  if (game.status !== 'noSaves') menu.push('addFolder');
  if (game.launch === 'program' && !game.running) menu.push('changeProgram');
  return { main, menu };
}
