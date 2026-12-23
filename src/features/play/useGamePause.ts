import { useEffect, useState } from 'react';
import type { GameView } from '../../api';
import { useApp } from '../../app/store';
import { errorText } from '../../lib/errors';
import { pauseChoice } from '../../lib/gameActions';

/** Whether a game is paused while Checkpoint is in front of it, and changing that for this game. */
export function useGamePause(game: GameView) {
  const { api, toast } = useApp();
  // The setting for every game; null until it is known.
  const [setting, setSetting] = useState<boolean | null>(null);
  useEffect(() => {
    api.getSettings().then(
      (s) => setSetting(s.pauseGames),
      () => {},
    );
  }, [api]);

  const change = async (action: 'pause' | 'dontPause') => {
    try {
      await api.setGamePause(game.key, pauseChoice(action, setting === true));
      toast({
        tone: 'success',
        title: action === 'pause' ? `${game.title} pauses behind Checkpoint` : `${game.title} keeps running behind Checkpoint`,
        detail: action === 'pause' ? undefined : 'It can still react to your controller while the overlay or console mode is open.',
      });
    } catch (e) {
      toast({ tone: 'danger', title: 'Choice not saved', detail: errorText(e) });
    }
  };
  return { setting, pauses: setting === null ? null : (game.pause ?? setting), change };
}
