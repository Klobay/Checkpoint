import { useState } from 'react';
import { useApp } from '../../app/store';
import type { GameView, SaveView } from '../../api';
import { errorText } from '../../lib/errors';
import { switchMessage } from '../../lib/saves';

/** Switch the save in the game's folder: `askSwitch` asks first, `switchTo` doesn't. The toast can undo it. */
export function useSwitchSave(game: GameView, saves: SaveView[] | null, reload: () => void) {
  const { api, confirm, toast, refresh } = useApp();
  const [switching, setSwitching] = useState<string | null>(null);

  const doSwitch = async (to: SaveView, from: SaveView, undo = false) => {
    setSwitching(to.id);
    try {
      await api.switchSave(game.key, to.id);
      await refresh();
      reload();
      toast({
        tone: 'success',
        title: undo ? `Back on ${to.name}` : `Now playing ${to.name}`,
        detail: undo ? 'The switch was undone.' : `Your progress in ${from.name} is kept.`,
        action: undo ? undefined : { label: 'Undo', run: () => doSwitch(from, to, true) },
      });
    } catch (e) {
      toast({ tone: 'danger', title: `Couldn't switch ${game.title}`, detail: errorText(e) });
    } finally {
      setSwitching(null);
    }
  };

  const from = saves?.find((s) => s.active);
  const switchTo = (to: SaveView) => {
    if (from && from.id !== to.id) doSwitch(to, from);
  };
  const askSwitch = async (to: SaveView) => {
    if (!from || from.id === to.id) return;
    const ok = await confirm({
      title: `Switch to ${to.name}?`,
      body: switchMessage(game, from.name, to.name),
      confirmLabel: 'Switch',
    });
    if (ok) switchTo(to);
  };

  return { askSwitch, switchTo, switching };
}
