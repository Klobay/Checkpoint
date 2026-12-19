import { useEffect, useState } from 'react';
import { useApp } from '../../app/store';
import type { BackupEntry } from '../../api';
import { errorText } from '../../lib/errors';

/** Backups for one game (or all), reloaded whenever the vault changes. */
export function useBackups(gameKey: string | null | undefined, all = false) {
  const { api, backupsVersion } = useApp();
  const [list, setList] = useState<BackupEntry[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    if (!all && !gameKey) {
      setList([]);
      return;
    }
    let live = true;
    api
      .listBackups(all ? null : gameKey)
      .then((l) => live && (setList(l), setError(null)))
      .catch((e) => live && setError(errorText(e)));
    return () => {
      live = false;
    };
  }, [api, gameKey, all, backupsVersion]);
  return { list, error };
}
