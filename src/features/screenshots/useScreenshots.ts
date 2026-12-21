import { useCallback, useEffect, useState } from 'react';
import type { Screenshot } from '../../api';
import { useApp } from '../../app/store';

export function useScreenshots(gameKey: string | null, limit = 6) {
  const { api } = useApp();
  const [shots, setShots] = useState<Screenshot[] | null>(null);
  const reload = useCallback(() => {
    api.listScreenshots(gameKey).then((s) => setShots(s.slice(0, limit)), () => setShots([]));
  }, [api, gameKey, limit]);
  useEffect(() => {
    reload();
    return api.onScreenshotSaved(reload);
  }, [api, reload]);
  return { shots, reload };
}
