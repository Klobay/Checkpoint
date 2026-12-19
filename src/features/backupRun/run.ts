import { useSyncExternalStore } from 'react';
import type { Api, BatchResult, BatchStep } from '../../api';
import { errorText } from '../../lib/errors';

/** A Backup page run. Kept outside the page so leaving and coming back shows it still going. */
export interface RunState {
  running: boolean;
  step: BatchStep | null;
  result: BatchResult | null;
  /** The run itself failed to start or was cut off. */
  error: string | null;
}

let state: RunState = { running: false, step: null, result: null, error: null };
const subs = new Set<() => void>();
const set = (patch: Partial<RunState>) => {
  state = { ...state, ...patch };
  subs.forEach((cb) => cb());
};

export function useBackupRun(): RunState {
  return useSyncExternalStore(
    (cb) => {
      subs.add(cb);
      return () => subs.delete(cb);
    },
    () => state,
  );
}

export function clearBackupResult() {
  set({ result: null, error: null });
}

export async function startBackupRun(api: Api, keys: string[], includeSettings: boolean, dest: string | null): Promise<BatchResult | null> {
  if (state.running) return null;
  set({ running: true, step: null, result: null, error: null });
  const off = api.onBatchStep((step) => set({ step }));
  try {
    const result = await api.backupGames(keys, includeSettings, dest);
    set({ running: false, step: null, result });
    return result;
  } catch (e) {
    set({ running: false, step: null, error: errorText(e) });
    return null;
  } finally {
    off();
  }
}
