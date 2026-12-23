import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import type { Api, GameView, LibraryPayload, Progress, UpdateInfo } from '../api';
import { coalesce } from '../lib/coalesce';
import { errorText } from '../lib/errors';
import { keepUnchanged, type Launcher } from '../lib/library';

export type Route = 'library' | 'game' | 'stats' | 'backup' | 'import' | 'activity' | 'settings';

export interface ToastInput {
  tone?: 'success' | 'danger' | 'info';
  title: string;
  detail?: string;
  action?: { label: string; run: () => void };
}
export interface Toast extends ToastInput {
  id: number;
  /** How long it stays, in ms; the toast runs its own timer so hovering can pause it. */
  duration: number;
}

export interface RestoreRequest {
  archive: string;
  /** Start with what the file is (imports), or go straight to where it goes (a backup Checkpoint made). */
  mode: 'import' | 'vault';
  gameKey?: string | null;
  /** The save the backup is of, when another one is being played. */
  from?: { save: string; playing: string };
}

export interface AddGamePrefill {
  key?: string;
  title?: string;
}

export interface ConfirmOptions {
  title: string;
  body: ReactNode;
  confirmLabel: string;
  danger?: boolean;
}

interface Ctx {
  api: Api;
  lib: LibraryPayload | null;
  route: Route;
  /** The screen shown before this one (drives the Library ↔ game expand). */
  prevRoute: Route | null;
  navigate(r: Route): void;
  selectedKey: string | null;
  select(key: string | null): void;
  /** Open a game's own page. */
  openGame(key: string): void;
  /** The tag picked above the grid; the Library shows its games. */
  launcher: Launcher;
  showLauncher(l: Launcher): void;
  refresh(): Promise<void>;
  scan(): Promise<void>;
  scanning: boolean;
  /** 'unchanged': nothing new since the newest backup, so none was made. */
  backup(game: GameView, label?: string | null): Promise<'saved' | 'unchanged' | 'failed'>;
  backingUp: Set<string>;
  toasts: Toast[];
  toast(t: ToastInput): void;
  dismissToast(id: number): void;
  restore: RestoreRequest | null;
  openRestore(r: RestoreRequest | null): void;
  /** Open a .checkpoint file: a single game goes to the restore wizard, a backup file to Import. */
  openFile(path: string): Promise<void>;
  /** The multi-game backup file shown on the Import page. */
  bundlePath: string | null;
  setBundlePath(p: string | null): void;
  /** A newer version of Checkpoint waiting to be installed. */
  update: UpdateInfo | null;
  setUpdate(u: UpdateInfo | null): void;
  addGame: AddGamePrefill | null;
  openAddGame(p: AddGamePrefill | null): void;
  confirm(o: ConfirmOptions): Promise<boolean>;
  confirmState: ConfirmOptions | null;
  closeConfirm(v: boolean): void;
  /** Bumped whenever backups change, so version lists can reload. */
  backupsVersion: number;
  /** Per-game counter bumped when a cover changes, so cached images reload. */
  coverVersions: Record<string, number>;
  bumpCover(key: string): void;
  /** Console mode: full screen, for a controller. */
  consoleMode: boolean;
  setConsoleMode(on: boolean): void;
}

const AppContext = createContext<Ctx | null>(null);
/** Apart from the rest: it changes many times a second while something runs. */
const ProgressContext = createContext<Progress | null>(null);

/** Where covers, banners and logos come from: apart from the rest, so a toast doesn't draw every cover again. */
const ArtContext = createContext<Pick<Ctx, 'api' | 'coverVersions'> | null>(null);

export function useArt() {
  const c = useContext(ArtContext);
  if (!c) throw new Error('useArt outside provider');
  return c;
}

/** What Checkpoint is busy with, or null. */
export const useProgress = () => useContext(ProgressContext);

export function useApp(): Ctx {
  const c = useContext(AppContext);
  if (!c) throw new Error('useApp outside provider');
  return c;
}

export function AppProvider({ api, children, surface = 'main' }: { api: Api; children: ReactNode; surface?: 'main' | 'overlay' }) {
  const [lib, setLibrary] = useState<LibraryPayload | null>(null);
  const setLib = useCallback((next: LibraryPayload) => setLibrary((l) => ({ ...next, games: keepUnchanged(l?.games ?? [], next.games) })), []);
  const [nav, setNav] = useState<{ route: Route; prev: Route | null }>({ route: 'library', prev: null });
  const route = nav.route;
  const setRoute = useCallback((r: Route) => setNav((n) => (n.route === r ? n : { route: r, prev: n.route })), []);
  const [selectedKey, setSelectedKey] = useState<string | null>(null);
  const [launcher, setLauncher] = useState<Launcher>('all');
  const openGame = useCallback(
    (key: string) => {
      setSelectedKey(key);
      setRoute('game');
    },
    [setRoute],
  );
  const showLauncher = useCallback(
    (l: Launcher) => {
      setLauncher(l);
      setRoute('library');
    },
    [setRoute],
  );
  const [scanning, setScanning] = useState(false);
  const [progress, setProgress] = useState<Progress | null>(null);
  const [backingUp, setBackingUp] = useState<Set<string>>(new Set());
  const [toasts, setToasts] = useState<Toast[]>([]);
  const [restore, setRestore] = useState<RestoreRequest | null>(null);
  const [bundlePath, setBundlePath] = useState<string | null>(null);
  const [update, setUpdate] = useState<UpdateInfo | null>(null);
  const [addGame, setAddGame] = useState<AddGamePrefill | null>(null);
  const [confirmState, setConfirmState] = useState<Ctx['confirmState']>(null);
  const [backupsVersion, setBackupsVersion] = useState(0);
  const [coverVersions, setCoverVersions] = useState<Record<string, number>>({});
  const [consoleMode, setConsoleMode] = useState(false);
  const bumpCover = useCallback((key: string) => setCoverVersions((v) => ({ ...v, [key]: (v[key] ?? 0) + 1 })), []);
  const toastId = useRef(0);
  const progressTimer = useRef<number | undefined>(undefined);

  const toast = useCallback((t: ToastInput) => {
    const id = ++toastId.current;
    setToasts((all) => [...all.slice(-3), { ...t, id, duration: t.action ? 8000 : 4500 }]);
  }, []);
  const dismissToast = useCallback((id: number) => setToasts((all) => all.filter((x) => x.id !== id)), []);

  const refresh = useMemo(
    () =>
      coalesce(async () => {
        try {
          setLib(await api.getLibrary());
          setBackupsVersion((v) => v + 1);
        } catch (e) {
          toast({ tone: 'danger', title: 'Could not load your library', detail: errorText(e) });
        }
      }),
    [api, setLib, toast],
  );

  const scan = useCallback(async () => {
    if (scanning) return;
    setScanning(true);
    try {
      const next = await api.scan();
      setLib(next);
      toast({ tone: 'success', title: 'Library up to date', detail: `${next.games.length} games` });
    } catch (e) {
      toast({ tone: 'danger', title: 'Scan failed', detail: errorText(e) });
    } finally {
      setScanning(false);
    }
  }, [api, scanning, setLib, toast]);

  const backup = useCallback(
    async (game: GameView, label: string | null = null) => {
      setBackingUp((s) => new Set(s).add(game.key));
      try {
        const e = await api.backupGame(game.key, label);
        if (!e) {
          toast({ tone: 'info', title: 'Nothing changed since the last backup', detail: game.title });
          return 'unchanged';
        }
        toast({ tone: 'success', title: `${game.title} backed up`, detail: `${e.fileCount} files saved` });
        await refresh();
        return 'saved';
      } catch (err) {
        toast({ tone: 'danger', title: `Couldn't back up ${game.title}`, detail: errorText(err) });
        return 'failed';
      } finally {
        setBackingUp((s) => {
          const n = new Set(s);
          n.delete(game.key);
          return n;
        });
      }
    },
    [api, refresh, toast],
  );

  const answer = useRef<((v: boolean) => void) | null>(null);
  const closeConfirm = useCallback((v: boolean) => {
    answer.current?.(v);
    answer.current = null;
    setConfirmState(null);
  }, []);
  const confirm = useCallback(
    (o: ConfirmOptions) =>
      new Promise<boolean>((resolve) => {
        // A question that takes the place of another answers it with no.
        answer.current?.(false);
        answer.current = resolve;
        setConfirmState(o);
      }),
    [],
  );

  const openFile = useCallback(
    async (path: string) => {
      try {
        if (await api.inspectBundle(path)) {
          setBundlePath(path);
          setRoute('import');
        } else setRestore({ archive: path, mode: 'import' });
      } catch (e) {
        toast({ tone: 'danger', title: 'Could not open that file', detail: errorText(e) });
      }
    },
    [api, setRoute, toast],
  );
  const openFileRef = useRef(openFile);
  openFileRef.current = openFile;

  useEffect(() => {
    refresh();
    if (surface === 'main') {
      api.startupArchive().then((p) => {
        if (p) openFileRef.current(p);
      });
      api.pendingUpdate().then((u) => u && setUpdate(u));
      api
        .getSettings()
        .then(async (s) => {
          if (!s.startConsole) return;
          if (!(await api.startedHidden())) return setConsoleMode(true);
          // Started in the tray: console mode waits until the window is opened.
          const off = api.onMainShown(() => {
            off();
            setConsoleMode(true);
          });
        })
        .catch(() => {});
    }
    const offOpen = surface === 'main' ? api.onOpenArchive((p) => openFileRef.current(p)) : () => {};
    const offUpdate = api.onUpdateAvailable(setUpdate);
    const offLib = api.onLibraryUpdated(() => refresh());
    const main = surface === 'main';
    const offSaved = api.onSessionSaved((s) => {
      if (main) toast({ tone: 'success', title: s.save ? `Progress saved to ${s.save}` : 'Progress saved', detail: s.title });
      refresh();
    });
    const offFailed = api.onSessionFailed((s) => main && toast({ tone: 'danger', title: `Couldn't save progress in ${s.title}`, detail: s.error }));
    const offSuggested = api.onSavesSuggested((s) => {
      if (main) toast({ tone: 'info', title: `Checkpoint found where ${s.title} saves`, detail: "Check it on the game's page." });
      refresh();
    });
    const offCloud = api.onCloudReplaced((c) => {
      toast({
        tone: 'danger',
        title: `${c.title}'s cloud put back ${c.other}`,
        detail: `Your ${c.played} progress is safe in Checkpoint. Quit now: if you keep playing, you're playing ${c.other}.`,
      });
      refresh();
    });
    const offProg = api.onProgress((p) => {
      setProgress(p);
      window.clearTimeout(progressTimer.current);
      if (p.done >= p.total) progressTimer.current = window.setTimeout(() => setProgress(null), 900);
    });
    return () => {
      offLib();
      offSaved();
      offFailed();
      offSuggested();
      offCloud();
      offUpdate();
      offOpen();
      offProg();
    };
  }, [api, refresh, surface]);

  const value = useMemo<Ctx>(
    () => ({
      api,
      lib,
      route,
      prevRoute: nav.prev,
      navigate: setRoute,
      selectedKey,
      select: setSelectedKey,
      openGame,
      launcher,
      showLauncher,
      refresh,
      scan,
      scanning,
      backup,
      backingUp,
      toasts,
      toast,
      dismissToast,
      restore,
      openRestore: setRestore,
      openFile,
      bundlePath,
      setBundlePath,
      update,
      setUpdate,
      coverVersions,
      bumpCover,
      consoleMode,
      setConsoleMode,
      addGame,
      openAddGame: setAddGame,
      confirm,
      confirmState,
      closeConfirm,
      backupsVersion,
    }),
    [
      api,
      lib,
      route,
      nav.prev,
      setRoute,
      selectedKey,
      openGame,
      launcher,
      showLauncher,
      refresh,
      scan,
      scanning,
      backup,
      backingUp,
      toasts,
      toast,
      dismissToast,
      restore,
      openFile,
      bundlePath,
      update,
      addGame,
      confirm,
      confirmState,
      closeConfirm,
      backupsVersion,
      coverVersions,
      bumpCover,
      consoleMode,
    ],
  );
  const art = useMemo(() => ({ api, coverVersions }), [api, coverVersions]);
  return (
    <AppContext.Provider value={value}>
      <ArtContext.Provider value={art}>
        <ProgressContext.Provider value={progress}>{children}</ProgressContext.Provider>
      </ArtContext.Provider>
    </AppContext.Provider>
  );
}
