// Talks to the setup window's Rust side; in a normal browser (for working on the design)
// it uses a stand-in: add ?update to see the update screen, ?fail to see a failure.
import { invoke } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';

export interface SetupInfo {
  version: string;
  /** Started by an installed copy of Checkpoint to update itself. */
  update: boolean;
  defaultDir: string;
  hasPayload: boolean;
}

export interface SetupApi {
  info(): Promise<SetupInfo>;
  pickFolder(current: string): Promise<string | null>;
  install(dir: string | null): Promise<void>;
  finish(desktopShortcut: boolean, open: boolean, dir: string | null): Promise<void>;
  minimize(): void;
  close(): void;
}

const inTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

const tauriApi: SetupApi = {
  info: () => invoke('setup_info'),
  pickFolder: (current) => invoke('pick_folder', { current }),
  install: (dir) => invoke('install', { dir }),
  finish: (desktopShortcut, open, dir) => invoke('finish', { desktopShortcut, open, dir }),
  minimize: () => void getCurrentWindow().minimize(),
  close: () => void getCurrentWindow().close(),
};

const params = new URLSearchParams(typeof location !== 'undefined' ? location.search : '');
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));

const mockApi: SetupApi = {
  info: async () => ({
    version: '0.2.0',
    update: params.has('update'),
    defaultDir: 'C:\\Users\\Ana\\AppData\\Local\\Checkpoint',
    hasPayload: true,
  }),
  pickFolder: async () => 'D:\\Games\\Checkpoint',
  install: async () => {
    await wait(2400);
    if (params.has('fail')) throw "A newer version of Checkpoint may already be installed, or Checkpoint couldn't be closed. Close Checkpoint and try again.";
  },
  finish: async () => {},
  minimize: () => {},
  close: () => {},
};

export const api: SetupApi = inTauri ? tauriApi : mockApi;

/** The uninstall window, which is part of Checkpoint itself (`?uninstall` in a browser). */
export interface UninstallApi {
  info(): Promise<{ backups: string[] }>;
  uninstall(removeSettings: boolean): Promise<void>;
  openBackups(): Promise<void>;
  minimize(): void;
  close(): void;
}

export const uninstallApi: UninstallApi = inTauri
  ? {
      info: () => invoke('uninstall_info'),
      uninstall: (removeSettings) => invoke('uninstall', { removeSettings }),
      openBackups: () => invoke('open_backups'),
      minimize: tauriApi.minimize,
      close: tauriApi.close,
    }
  : {
      info: async () => ({ backups: params.has('empty') ? [] : ['C:\\Users\\Ana\\Documents\\Checkpoint\\Vault', 'E:\\Checkpoint backups'] }),
      uninstall: async () => {
        await wait(1800);
        if (params.has('fail')) throw "Checkpoint is still busy with a backup or restore. Wait until it's done, then try again.";
      },
      openBackups: async () => {},
      minimize: () => {},
      close: () => {},
    };
