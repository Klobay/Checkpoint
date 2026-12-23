import type { Api } from './types';

export * from './types';

/** True inside the Tauri shell; false in a plain browser (dev preview, tests). */
export const inTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

async function createTauriApi(): Promise<Api> {
  const { invoke, convertFileSrc } = await import('@tauri-apps/api/core');
  const { listen } = await import('@tauri-apps/api/event');
  const { getCurrentWindow } = await import('@tauri-apps/api/window');
  const { getCurrentWebview } = await import('@tauri-apps/api/webview');
  const dialog = await import('@tauri-apps/plugin-dialog');
  const win = getCurrentWindow();

  const sub = <T>(event: string, cb: (payload: T) => void) => {
    let off: (() => void) | null = null;
    let cancelled = false;
    listen<T>(event, (e) => cb(e.payload)).then((u) => (cancelled ? u() : (off = u)));
    return () => {
      cancelled = true;
      off?.();
    };
  };

  return {
    getLibrary: () => invoke('get_library'),
    scan: () => invoke('scan'),
    backupGame: (key, label = null) => invoke('backup_game', { key, label }),
    backupAllChanged: () => invoke('backup_all_changed'),
    playGame: (gameKey, program = null) => invoke('play_game', { gameKey, program }),
    stopGame: (gameKey) => invoke('stop_game', { gameKey }),
    focusGame: (gameKey) => invoke('focus_game', { gameKey }),
    programCandidates: (gameKey) => invoke('program_candidates_of', { gameKey }),
    chosenProgram: (gameKey) => invoke('chosen_program', { gameKey }),
    setProgram: (gameKey, program) => invoke('set_program', { gameKey, program }),
    backupGames: (keys, includeSettings, dest) => invoke('backup_games', { keys, includeSettings, dest }),
    defaultBackupFile: () => invoke('default_backup_file'),
    inspectBundle: (path) => invoke('inspect_bundle', { path }),
    extractBundleGame: (path, file) => invoke('extract_bundle_game', { path, file }),
    restoreBundleSettings: (path) => invoke('restore_bundle_settings', { path }),
    listAppBackups: () => invoke('list_app_backups'),
    restoreAppBackup: (path) => invoke('restore_app_backup', { path }),
    listBackups: (gameKey = null) => invoke('list_backups', { gameKey }),
    setBackupLabel: (id, label) => invoke('set_backup_label', { id, label }),
    setBackupPinned: (id, pinned) => invoke('set_backup_pinned', { id, pinned }),
    deleteBackup: (id) => invoke('delete_backup', { id }),
    listSaves: (gameKey) => invoke('list_saves', { gameKey }),
    createSave: (gameKey, name, source) => invoke('create_save', { gameKey, name, source }),
    renameSave: (gameKey, saveId, name) => invoke('rename_save', { gameKey, saveId, name }),
    deleteSave: (gameKey, saveId) => invoke('delete_save', { gameKey, saveId }),
    switchSave: (gameKey, saveId) => invoke('switch_save', { gameKey, saveId }),
    resolveReview: (gameKey, choice) => invoke('resolve_review', { gameKey, choice }),
    exportBackup: (id, dest) => invoke('export_backup', { id, dest }),
    inspectArchive: (path) => invoke('inspect_archive', { path }),
    importArchive: (path) => invoke('import_archive', { path }),
    planRestore: (archive, gameKey, overrides) => invoke('plan_restore', { archive, gameKey, overrides }),
    applyRestore: (plan, safety) => invoke('apply_restore', { plan, safety }),
    undoRestore: (outcome) => invoke('undo_restore', { outcome }),
    addCustomGame: (title, saveDirs, installDir, key) => invoke('add_custom_game', { title, saveDirs, installDir, key }),
    removeCustomGame: (key) => invoke('remove_custom_game', { key }),
    useSaveFolder: (key, path) => invoke('use_save_folder', { key, path }),
    rejectSaveFolder: (key, path) => invoke('reject_save_folder', { key, path }),
    removeGame: (key, permanent) => invoke('remove_game', { key, permanent }),
    listRemoved: () => invoke('list_removed'),
    restoreRemoved: (key) => invoke('restore_removed', { key }),
    searchManifest: (query) => invoke('search_manifest', { query }),
    getSettings: () => invoke('get_settings'),
    saveSettings: (settings) => invoke('save_settings', { settings }),
    getActivity: () => invoke('get_activity'),
    openPath: (path) => invoke('open_path', { path }),
    appInfo: () => invoke('app_info'),
    markVersionSeen: (version) => invoke('mark_version_seen', { version }),
    updateManifest: () => invoke('update_manifest'),
    startupArchive: () => invoke('startup_archive'),
    onOpenArchive: (cb) => sub('open-archive', cb),
    startedHidden: () => invoke('started_hidden'),
    onMainShown: (cb) => sub('main-shown', () => cb()),
    getAutostart: () => invoke('get_autostart'),
    setAutostart: (on) => invoke('set_autostart', { on }),
    artUrl: (key, version) => convertFileSrc(key, 'art') + (version ? `?v=${version}` : ''),
    bannerUrl: (key, version) => convertFileSrc(key, 'art') + (version ? `?banner&v=${version}` : '?banner'),
    logoUrl: (key, version) => convertFileSrc(key, 'art') + (version ? `?logo&v=${version}` : '?logo'),
    setCover: (key, path, banner = false) => invoke('set_cover', { key, path, banner }),
    resetCover: (key, banner = false) => invoke('reset_cover', { key, banner }),
    pickImage: async () => {
      const r = await dialog.open({
        multiple: false,
        title: 'Choose a cover image',
        filters: [{ name: 'Image', extensions: ['jpg', 'jpeg', 'png', 'webp'] }],
      });
      return typeof r === 'string' ? r : null;
    },
    pickFolder: async (title) => {
      const r = await dialog.open({ directory: true, multiple: false, title });
      return typeof r === 'string' ? r : null;
    },
    pickFiles: async (title) => {
      const r = await dialog.open({ directory: false, multiple: true, title });
      return Array.isArray(r) ? r : typeof r === 'string' ? [r] : [];
    },
    pickArchive: async () => {
      const r = await dialog.open({
        multiple: false,
        title: 'Choose a Checkpoint file',
        filters: [{ name: 'Checkpoint file', extensions: ['checkpoint'] }],
      });
      return typeof r === 'string' ? r : null;
    },
    pickSaveLocation: async (defaultName, title) =>
      (await dialog.save({
        title: title ?? 'Export backup',
        defaultPath: defaultName,
        filters: [{ name: 'Checkpoint file', extensions: ['checkpoint'] }],
      })) ?? null,
    checkUpdate: () => invoke('check_update'),
    pendingUpdate: () => invoke('pending_update'),
    installUpdate: () => invoke('install_update'),
    openReleasesPage: () => invoke('open_releases_page'),
    storageReport: () => invoke('storage_report'),
    freeUpSpace: () => invoke('free_up_space'),
    checkBackups: () => invoke('check_backups'),
    moveBackups: (dir) => invoke('move_backups', { picked: dir }),
    onUpdateAvailable: (cb) => sub('update-available', cb),
    onUpdateProgress: (cb) => sub('update-progress', cb),
    onProgress: (cb) => sub('progress', cb),
    onLibraryUpdated: (cb) => sub('library-updated', () => cb()),
    onSessionSaved: (cb) => sub('session-saved', cb),
    onSessionFailed: (cb) => sub('session-failed', cb),
    onSavesSuggested: (cb) => sub('saves-suggested', cb),
    onCloudReplaced: (cb) => sub('cloud-replaced', cb),
    onBatchStep: (cb) => sub('backup-batch', cb),
    onFileDrop: (cb) => {
      let off: (() => void) | null = null;
      let cancelled = false;
      getCurrentWebview()
        .onDragDropEvent((e) => {
          const p = e.payload;
          if (p.type === 'over' || p.type === 'enter') cb('paths' in p ? p.paths : [], 'over');
          else if (p.type === 'drop') cb(p.paths, 'drop');
          else cb([], 'leave');
        })
        .then((u) => (cancelled ? u() : (off = u)));
      return () => {
        cancelled = true;
        off?.();
      };
    },
    window: {
      minimize: () => void win.minimize(),
      toggleMaximize: () => void win.toggleMaximize(),
      close: () => void win.close(),
      setFullscreen: (on) => void win.setFullscreen(on),
    },
    overlay: {
      toggle: () => void invoke('overlay_toggle'),
      hide: (restoreFocus = true) => void invoke('overlay_hide', { restoreFocus }),
      openMain: (gameKey = null) => void invoke('overlay_open_main', { gameKey }),
      onShown: (cb) => sub<number | null>('overlay-shown', (id) => cb(id ?? null)),
      frameUrl: (frame) => `${convertFileSrc('screen', 'art')}?overlay-frame=${frame}`,
      onHidden: (cb) => sub('overlay-hidden', () => cb()),
      onOpenGame: (cb) => sub<string>('overlay-open-game', cb),
      screenshot: (gameKey) => invoke('overlay_screenshot', { gameKey }),
    },
    getPlaytime: () => invoke('get_playtime'),
    setFavorite: (gameKey, favorite) => invoke('set_favorite', { gameKey, favorite }),
    secondPlaceStatus: () => invoke('second_place_status'),
    setSecondPlace: (picked) => invoke('set_second_place', { picked }),
    copyToSecondPlace: () => invoke('copy_to_second_place'),
    onSecondPlace: (cb) => sub('second-place-updated', () => cb()),
    openUninstaller: () => invoke('open_uninstaller'),
    setGamePause: (gameKey, pause) => invoke('set_game_pause', { gameKey, pause }),
    setConsoleMode: (on) => void invoke('set_console_mode', { on }),
    power: (action) => invoke('power', { action }),
    controllerBattery: () => invoke('controller_battery'),
    listScreenshots: (gameKey) => invoke('list_screenshots', { gameKey }),
    screenshotsFolder: (gameKey) => invoke('screenshots_folder', { gameKey }),
    screenshotUrl: (gameKey, name, thumb = false) => `${convertFileSrc(gameKey ?? 'desktop', 'art')}?shot=${encodeURIComponent(name)}${thumb ? '&thumb' : ''}`,
    onScreenshotSaved: (cb) => sub('screenshot-saved', () => cb()),
  };
}

let apiPromise: Promise<Api> | null = null;

/** The backend: Tauri commands in the app, an in-memory mock in a browser. */
export function getApi(): Promise<Api> {
  if (!apiPromise) {
    apiPromise = inTauri ? createTauriApi() : import('./mock').then((m) => m.createMockApi());
  }
  return apiPromise;
}
