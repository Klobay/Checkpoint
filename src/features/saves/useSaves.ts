import { useCallback, useEffect, useState } from 'react';
import { useApp } from '../../app/store';
import type { SaveView } from '../../api';

/** A game's saves, reloaded whenever the vault changes. */
export function useSaves(gameKey: string) {
  const { api, backupsVersion } = useApp();
  const [saves, setSaves] = useState<SaveView[] | null>(null);
  const [tick, setTick] = useState(0);
  useEffect(() => {
    let live = true;
    api
      .listSaves(gameKey)
      .then((s) => live && setSaves(s))
      .catch(() => live && setSaves([]));
    return () => {
      live = false;
    };
  }, [api, gameKey, backupsVersion, tick]);
  const reload = useCallback(() => setTick((t) => t + 1), []);
  return { saves, reload };
}
