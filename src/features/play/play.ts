import type { GameView } from '../../api';

type PlayState = Pick<GameView, 'running' | 'launch'>;

/** How long Play waits for the game to show up before going back to normal. */
export const PLAY_WAIT_MS = 3 * 60_000;

export const CLOSE_FIRST = 'Close the game first';

export function canPlay(game: PlayState): boolean {
  return game.launch !== null;
}

export function playLabel(game: PlayState, starting: boolean): string {
  if (game.running) return 'Playing';
  return starting ? 'Starting…' : 'Play';
}
