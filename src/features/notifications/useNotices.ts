import { useCallback, useState, useSyncExternalStore } from 'react';
import { useApp } from '../../app/store';
import { errorText } from '../../lib/errors';
import { plural } from '../../lib/format';
import { clearedNotices, notifications, type ClearedNotices } from '../../lib/library';

const KEY = 'checkpoint.clearedNotices';

function load(): ClearedNotices {
  try {
    return JSON.parse(localStorage.getItem(KEY) ?? '{}') as ClearedNotices;
  } catch {
    return {};
  }
}

/** Shared by the bell and console mode, and kept between launches. */
let cleared = load();
const listeners = new Set<() => void>();
const subscribe = (cb: () => void) => {
  listeners.add(cb);
  return () => void listeners.delete(cb);
};

/** Games that need something from the user: an answer, a backup or a restore. */
export function useNotices() {
  const { lib, api, toast, refresh } = useApp();
  const seen = useSyncExternalStore(subscribe, () => cleared);
  const [backingUpAll, setBackingUpAll] = useState(false);
  const games = lib?.games ?? [];
  const notices = notifications(games, seen);

  /** Hides what is listed now; a game comes back once its saves change. */
  const clear = () => {
    cleared = clearedNotices(games);
    localStorage.setItem(KEY, JSON.stringify(cleared));
    listeners.forEach((cb) => cb());
  };

  const backUpAll = useCallback(async () => {
    setBackingUpAll(true);
    try {
      const done = await api.backupAllChanged();
      toast({ tone: 'success', title: `${plural(done.length, 'game')} backed up` });
      refresh();
    } catch (e) {
      toast({ tone: 'danger', title: 'Some backups failed', detail: errorText(e) });
    } finally {
      setBackingUpAll(false);
    }
  }, [api, toast, refresh]);

  return { ...notices, hidden: notifications(games).count - notices.count, clear, backUpAll, backingUpAll };
}
