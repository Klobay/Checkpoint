import { useCallback, useState } from 'react';
import type { GameView } from '../../api';
import { useApp } from '../../app/store';
import { errorText } from '../../lib/errors';

export function useResume(game: GameView | null) {
  const { api, toast } = useApp();
  const [busy, setBusy] = useState(false);
  const run = useCallback(async () => {
    if (!game?.running || busy) return false;
    setBusy(true);
    try {
      const found = await api.focusGame(game.key);
      if (!found) toast({ tone: 'danger', title: `Couldn't find ${game.title}'s window`, detail: 'Switch to it with Alt+Tab, or stop it and play again.' });
      return found;
    } catch (e) {
      toast({ tone: 'danger', title: `Couldn't bring ${game.title} back`, detail: errorText(e) });
      return false;
    } finally {
      setBusy(false);
    }
  }, [api, toast, game, busy]);
  return { run, busy };
}
