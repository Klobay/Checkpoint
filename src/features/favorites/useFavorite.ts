import { useEffect, useState } from 'react';
import type { GameView } from '../../api';
import { useApp } from '../../app/store';
import { errorText } from '../../lib/errors';

export function useFavorite(game: GameView | null) {
  const { api, toast } = useApp();
  const [pending, setPending] = useState<boolean | null>(null);
  const on = pending ?? game?.favorite ?? false;
  useEffect(() => {
    if (pending !== null && game?.favorite === pending) setPending(null);
  }, [pending, game?.favorite]);
  const toggle = async () => {
    if (!game) return;
    const next = !on;
    setPending(next);
    try {
      await api.setFavorite(game.key, next);
    } catch (e) {
      setPending(null);
      toast({ tone: 'danger', title: "Couldn't change your favorites", detail: errorText(e) });
    }
  };
  return { on, toggle };
}
