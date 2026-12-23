import { useState } from 'react';
import { useApp } from '../../app/store';
import { errorText } from '../../lib/errors';

/** Looking for a new version of Checkpoint, and installing it (it restarts by itself). Both resolve to whether that worked. */
export function useUpdates() {
  const { api, toast, setUpdate } = useApp();
  const [checking, setChecking] = useState(false);
  const [installing, setInstalling] = useState(false);
  /** 0–1 while the new version downloads; null while its size isn't known. */
  const [progress, setProgress] = useState<number | null>(null);

  const check = async () => {
    setChecking(true);
    try {
      const u = await api.checkUpdate();
      setUpdate(u);
      if (!u) toast({ tone: 'success', title: 'Checkpoint is up to date' });
      return true;
    } catch (e) {
      toast({ tone: 'danger', title: "Couldn't check for updates", detail: errorText(e) });
      return false;
    } finally {
      setChecking(false);
    }
  };

  const install = async () => {
    setInstalling(true);
    setProgress(null);
    const off = api.onUpdateProgress((p) => setProgress(p.total ? p.done / p.total : null));
    try {
      await api.installUpdate();
      return true;
    } catch (e) {
      toast({ tone: 'danger', title: 'The update was not installed', detail: errorText(e) });
      return false;
    } finally {
      off();
      setInstalling(false);
    }
  };

  return { check, checking, install, installing, progress };
}
