// Mirrors the Rust types serialized by src-tauri (camelCase).

export type Store = 'steam' | 'epic' | 'gog' | 'ea' | 'ubisoft' | 'battlenet' | 'xbox' | 'other' | 'manual' | 'savesonly';

export type GameStatus = 'protected' | 'changed' | 'neverBackedUp' | 'restorable' | 'noSaves' | 'needsReview';

export interface RootView {
  template: string;
  path: string;
}

export interface GameView {
  key: string;
  title: string;
  store: Store;
  storeId: string | null;
  steamId: number | null;
  installed: boolean;
  installDir: string | null;
  hasArt: boolean;
  /** The user picked this game's cover image. */
  customCover: boolean;
  /** The user picked the banner image themselves. */
  customBanner: boolean;
  roots: RootView[];
  registryKeys: string[];
  size: number;
  fileCount: number;
  lastModified: string | null;
  lastBackup: string | null;
  backupCount: number;
  status: GameStatus;
  custom: boolean;
  /** Name of the save that is in the game's folder now. */
  activeSave: string;
  saveCount: number;
  /** False for Xbox app games: their saves can't be swapped safely. */
  canSwitch: boolean;
  /** A program from the game's install folder is running. */
  running: boolean;
  /** How Play starts the game: a launcher link or its program; null: no Play button. */
  launch: 'url' | 'program' | null;
  /** Steam Cloud keeps this game's saves. */
  steamCloud: boolean;
  /** When the game was last played, as far as Checkpoint saw. */
  lastPlayed: string | null;
  /** When the session running now started. */
  playingSince: string | null;
  /** Time played in total, in seconds, as far as Checkpoint saw. */
  playtimeSecs: number;
  favorite: boolean;
  /** Whether to pause this game behind Checkpoint, when it differs from the setting. */
  pause: boolean | null;
  /** The game or its launcher keeps saves in its own cloud. */
  ownCloud: boolean;
  /** Folders that may hold this game's saves, for the user to confirm (only when none were found). */
  suggestions: SaveSuggestion[];
}

/** A folder that may hold a game's saves, and why Checkpoint thinks so. */
export interface SaveSuggestion {
  path: string;
  reason: 'steam' | 'played' | 'name';
  fileCount: number;
  size: number;
  lastModified: string | null;
}

/** What pressing Play did. */
export type PlayResult =
  | { kind: 'launched' }
  /** Several programs could be the game: pick one, then Play again. */
  | { kind: 'pick'; candidates: string[] }
  /** The save folder holds files Checkpoint can't place; the user answers first. */
  | { kind: 'review'; message: string };

export interface SessionSaved {
  title: string;
  save: string;
}

export interface SessionFailed {
  title: string;
  error: string;
}

/** Checkpoint found where a game saves after it closed. */
export interface CloudReplaced {
  title: string;
  /** The save being played. */
  played: string;
  /** The save whose files came back. */
  other: string;
}

export interface SavesSuggested {
  title: string;
}

export interface LibraryPayload {
  games: GameView[];
  scannedAt: string | null;
  vaultDir: string;
  vaultBytes: number;
  vaultError: string | null;
}

export interface SecondPlaceStatus {
  dir: string;
  /** The drive is connected. */
  available: boolean;
  copying: boolean;
  waiting: number;
  lastCopied: string | null;
  error: string | null;
  /** Both folders are on one drive. */
  sameDrive: boolean;
}

export type BackupKind = 'manual' | 'scheduled' | 'safety' | 'imported';

export interface BackupEntry {
  id: string;
  gameKey: string;
  title: string;
  path: string;
  created: string;
  size: number;
  fileCount: number;
  label: string | null;
  pinned: boolean;
  pinnedUntil: string | null;
  kind: BackupKind;
  fingerprint: string;
  machine: string;
  /** The save (slot) this backup belongs to. */
  slot: string;
  /** Made while the game was running. */
  whilePlaying: boolean;
}

/** One of a game's named saves. Its current state is its newest backup. */
export interface SaveView {
  id: string;
  name: string;
  created: string;
  /** In the game's folder now ("Playing now"). */
  active: boolean;
  updated: string | null;
  size: number;
  versions: number;
  latestId: string | null;
}

/** Where files found in a save folder belong. */
export type ReviewChoice = { kind: 'save'; id: string } | { kind: 'new'; name: string };

export type SaveSource = { kind: 'current' } | { kind: 'files'; paths: string[] } | { kind: 'archive'; path: string };

export interface SwitchOutcome {
  from: string;
  to: string;
  written: number;
  skipped: number;
  removed: number;
  savedProgress: BackupEntry | null;
}

export interface ImportPreview {
  path: string;
  title: string;
  archiveKey: string;
  matchedKey: string | null;
  matchedBy: 'key' | 'steam' | 'gog' | 'title' | null;
  installed: boolean;
  installDir: string | null;
  steamId: number | null;
  label: string | null;
  created: string;
  machine: string;
  fileCount: number;
  size: number;
  roots: string[];
  hasRegistry: boolean;
  inVault: boolean;
}

export type FileStatus = 'new' | 'identical' | 'diskNewer' | 'diskOlder' | 'different';

export interface PlannedRoot {
  template: string;
  original: string;
  target: string | null;
  overridden: boolean;
}

export interface PlanItem {
  root: number;
  rel: string;
  targetRel: string;
  status: FileStatus;
  archiveSize: number;
  archiveModified: string;
  diskSize: number | null;
  diskModified: string | null;
}

/** A save file on this PC that the backup doesn't have. */
export interface PlanExtra {
  template: string;
  folder: string;
  rel: string;
  size: number;
  modified: string;
}

export interface RestorePlan {
  archive: string;
  game: { key: string; title: string; steam?: number | null; gog?: number | null };
  label: string | null;
  created: string;
  sourceMachine: string;
  roots: PlannedRoot[];
  items: PlanItem[];
  overwrites: number;
  hasRegistry: boolean;
  extras: PlanExtra[];
  /** Remove the extras, so the save folder is exactly what was backed up. */
  clearExtras: boolean;
}

export interface RestoreOutcome {
  gameKey: string;
  written: number;
  skipped: number;
  /** Files removed because the backup doesn't have them. */
  removed: number;
  failed: string | null;
  /** It stopped, and the files that were there before are back. */
  putBack: boolean;
  safetyBackup: BackupEntry | null;
  created: string[];
}

/** Every backup read back. */
export interface CheckReport {
  checked: number;
  /** Damaged backups made whole again from the second place. */
  mended: number;
  /** Backups that can't be restored completely. */
  damaged: BackupEntry[];
}

export interface MovedBackups {
  settings: Settings;
  copied: number;
  /** Damaged backups, which stay in the old folder only. */
  failed: number;
  oldDir: string;
}

/** A newer version of Checkpoint, ready to install. */
export interface UpdateInfo {
  version: string;
  notes: string | null;
  date: string | null;
  /** This copy runs without being installed, so the new version is downloaded by hand. */
  portable: boolean;
}

export interface UpdateProgress {
  done: number;
  total: number | null;
}

export interface RemovedGame {
  key: string;
  title: string;
  permanent: boolean;
  at: string;
}

export interface Settings {
  vaultDir: string | null;
  /** Every backup is also copied here; changed with `setSecondPlace`. */
  secondDir: string | null;
  scanRoots: string[];
  scheduleHours: number | null;
  /** Also back up every so many minutes while a game runs. Only with a schedule. */
  playBackupMinutes: number | null;
  retention: number;
  downloadArt: boolean;
  /** Folder the Backup page last saved a backup file to. */
  backupDir: string | null;
  tray: boolean;
  /** Look for a new version of Checkpoint at startup and once a day. */
  autoUpdateCheck: boolean;
  /** Open in console mode: full screen, for a controller. */
  startConsole: boolean;
  /** Console mode only: sound effects, their volume (0–100), controller vibration, the clock. */
  consoleSounds: boolean;
  consoleVolume: number;
  consoleVibration: boolean;
  consoleClock: boolean;
  /** Console mode: darken the screen when nothing was pressed for a while. */
  consoleDim: boolean;
  overlayEnabled: boolean;
  /** Keyboard shortcut that opens the overlay, like "Shift+F1". */
  overlayShortcut: string;
  /** Controller buttons held to open the overlay. */
  overlayPad: PadCombo;
  /** Freeze running games while the overlay or console mode is in front. */
  pauseGames: boolean;
  /** The version whose What's new was last shown. */
  lastSeenVersion: string;
  manifestChecked: string | null;
  manifestEtag: string | null;
}

export type ActivityKind = 'scan' | 'backup' | 'restore' | 'import' | 'error';

export interface ActivityEntry {
  id: string;
  at: string;
  kind: ActivityKind;
  title: string;
  detail: string;
  ok: boolean;
}

export interface AppInfo {
  version: string;
  manifestGames: number;
  manifestSource: string;
  manifestChecked: string | null;
  dataDir: string;
  machine: string;
  /** Installed by the setup, so it can be uninstalled. */
  canUninstall: boolean;
}

export interface Progress {
  op: 'scan' | 'backup' | 'restore' | string;
  done: number;
  total: number;
  label: string;
}

/** A backup of Checkpoint's own settings and hand-added games, stored in the history folder. */
export interface AppBackupInfo {
  path: string;
  created: string;
  machine: string;
  customCount: number;
}

export interface BatchFailure {
  key: string;
  title: string;
  error: string;
}

export interface BatchResult {
  backedUp: BackupEntry[];
  failed: BatchFailure[];
  settings: AppBackupInfo | null;
  settingsError: string | null;
  /** The backup file written for this run. */
  file: string | null;
  fileError: string | null;
}

/** One game inside a multi-game backup file. */
export interface BundleGame {
  key: string;
  title: string;
  file: string;
  created: string;
  size: number;
  fileCount: number;
}

/** A backup file made on the Backup page. */
export interface BundleInfo {
  format: number;
  app: string;
  created: string;
  machine: string;
  games: BundleGame[];
  hasSettings: boolean;
}

/** Sent before each game of a Backup page run. */
export interface BatchStep {
  index: number;
  total: number;
  title: string;
}

export interface Api {
  getLibrary(): Promise<LibraryPayload>;
  scan(): Promise<LibraryPayload>;
  /** Back up now; null when nothing changed since the newest backup of the save being played. */
  backupGame(key: string, label?: string | null): Promise<BackupEntry | null>;
  backupAllChanged(): Promise<BackupEntry[]>;
  /** Start the game with the save being played; `program` picks (and remembers) which program. */
  playGame(key: string, program?: string | null): Promise<PlayResult>;
  /** End the running game's programs; how many were ended. */
  stopGame(key: string): Promise<number>;
  /** Bring the running game's window to the front; false when none was found. */
  focusGame(key: string): Promise<boolean>;
  /** Programs in the game's folder that could be the game. */
  programCandidates(key: string): Promise<string[]>;
  /** The program Play starts, when the user picked one. */
  chosenProgram(key: string): Promise<string | null>;
  setProgram(key: string, program: string): Promise<void>;
  /** Back up the chosen games one after another; one failure doesn't stop the rest. */
  /** Back up games into History, then (with `dest`) pack them into one backup file. */
  backupGames(keys: string[], includeSettings: boolean, dest: string | null): Promise<BatchResult>;
  defaultBackupFile(): Promise<string>;
  /** The games in a multi-game backup file; null for a single game's archive. */
  inspectBundle(path: string): Promise<BundleInfo | null>;
  /** Copy one game out of a backup file; returns the archive path for the restore wizard. */
  extractBundleGame(path: string, file: string): Promise<string>;
  restoreBundleSettings(path: string): Promise<LibraryPayload>;
  listAppBackups(): Promise<AppBackupInfo[]>;
  /** Put back settings and hand-added games from a settings backup, then rescan. */
  restoreAppBackup(path: string): Promise<LibraryPayload>;
  listBackups(gameKey?: string | null): Promise<BackupEntry[]>;
  setBackupLabel(id: string, label: string | null): Promise<BackupEntry>;
  setBackupPinned(id: string, pinned: boolean): Promise<BackupEntry>;
  deleteBackup(id: string): Promise<void>;
  exportBackup(id: string, dest: string): Promise<string>;
  inspectArchive(path: string): Promise<ImportPreview>;
  importArchive(path: string): Promise<BackupEntry>;
  planRestore(archive: string, gameKey: string | null, overrides: Record<number, string>): Promise<RestorePlan>;
  applyRestore(plan: RestorePlan, safety: boolean): Promise<RestoreOutcome>;
  undoRestore(outcome: RestoreOutcome): Promise<void>;
  addCustomGame(title: string, saveDirs: string[], installDir: string | null, key: string | null): Promise<LibraryPayload>;
  removeCustomGame(key: string): Promise<LibraryPayload>;
  /** "Use this folder": a suggested folder becomes one of the game's save folders. */
  useSaveFolder(key: string, path: string): Promise<LibraryPayload>;
  /** "Not this one": never suggest this folder for this game again. */
  rejectSaveFolder(key: string, path: string): Promise<LibraryPayload>;
  /** Take a game out of the library; saves and backups stay. */
  removeGame(key: string, permanent: boolean): Promise<LibraryPayload>;
  listRemoved(): Promise<RemovedGame[]>;
  restoreRemoved(key: string): Promise<LibraryPayload>;
  searchManifest(query: string): Promise<string[]>;
  getSettings(): Promise<Settings>;
  saveSettings(settings: Settings): Promise<Settings>;
  getActivity(): Promise<ActivityEntry[]>;
  openPath(path: string): Promise<void>;
  appInfo(): Promise<AppInfo>;
  /** Remember that What's new for `version` was shown. */
  markVersionSeen(version: string): Promise<void>;
  updateManifest(): Promise<number>;
  /** Ask for a newer version of Checkpoint; null when up to date. */
  checkUpdate(): Promise<UpdateInfo | null>;
  /** The update found earlier this session, if any. */
  pendingUpdate(): Promise<UpdateInfo | null>;
  /** Download, install and restart into the pending update. */
  installUpdate(): Promise<void>;
  /** Open the latest release on GitHub, for portable copies. */
  openReleasesPage(): Promise<void>;
  /** What the history takes on disk, per game (biggest first). */
  storageReport(): Promise<StorageReport>;
  /** Thin old versions of every game and remove files no version uses. Returns bytes freed. */
  freeUpSpace(): Promise<number>;
  /** Read every backup back, and mend damaged ones from the second place. */
  checkBackups(): Promise<CheckReport>;
  /** Use another backups folder (null: the default one) and copy every backup into it. */
  moveBackups(dir: string | null): Promise<MovedBackups>;
  onUpdateAvailable(cb: (u: UpdateInfo) => void): () => void;
  onUpdateProgress(cb: (p: UpdateProgress) => void): () => void;
  startupArchive(): Promise<string | null>;
  /** A backup file was opened while Checkpoint was already running. */
  onOpenArchive(cb: (path: string) => void): () => void;
  /** Windows started Checkpoint in the tray and its window hasn't been opened yet. */
  startedHidden(): Promise<boolean>;
  onMainShown(cb: () => void): () => void;
  /** Whether Windows starts Checkpoint when you sign in. */
  getAutostart(): Promise<boolean>;
  setAutostart(on: boolean): Promise<boolean>;
  listSaves(gameKey: string): Promise<SaveView[]>;
  createSave(gameKey: string, name: string, source: SaveSource): Promise<{ id: string; name: string; created: string }>;
  renameSave(gameKey: string, saveId: string, name: string): Promise<void>;
  deleteSave(gameKey: string, saveId: string): Promise<void>;
  switchSave(gameKey: string, saveId: string): Promise<SwitchOutcome>;
  /** Store the files in the folder in a save, make it the one being played; returns its name. */
  resolveReview(gameKey: string, choice: ReviewChoice): Promise<string>;
  /** URL for a game's cover art (may 404; callers fall back to a monogram). `version` busts the image cache. */
  artUrl(key: string, version?: number): string;
  /** The game's wide background image. */
  bannerUrl(key: string, version?: number): string;
  /** The game's logo (its name as artwork, transparent), shown over the banner. */
  logoUrl(key: string, version?: number): string;
  /** Use an image file as the game's cover. */
  /** Use the image at `path` as the game's cover, or its banner when `banner`. */
  setCover(key: string, path: string, banner?: boolean): Promise<LibraryPayload>;
  /** Forget the picked cover and look the game up online again. */
  resetCover(key: string, banner?: boolean): Promise<LibraryPayload>;
  pickImage(): Promise<string | null>;
  pickFolder(title: string): Promise<string | null>;
  pickFiles(title: string): Promise<string[]>;
  pickArchive(): Promise<string | null>;
  pickSaveLocation(defaultName: string, title?: string): Promise<string | null>;
  onProgress(cb: (p: Progress) => void): () => void;
  onLibraryUpdated(cb: () => void): () => void;
  /** A game closed and its progress was stored in the save being played. */
  onSessionSaved(cb: (s: SessionSaved) => void): () => void;
  onSessionFailed(cb: (s: SessionFailed) => void): () => void;
  onSavesSuggested(cb: (s: SavesSuggested) => void): () => void;
  onCloudReplaced(cb: (s: CloudReplaced) => void): () => void;
  onBatchStep(cb: (s: BatchStep) => void): () => void;
  onFileDrop(cb: (paths: string[], kind: 'over' | 'drop' | 'leave') => void): () => void;
  window: { minimize(): void; toggleMaximize(): void; close(): void; setFullscreen(on: boolean): void };
  overlay: OverlayApi;
  getPlaytime(): Promise<Playtime>;
  setFavorite(gameKey: string, favorite: boolean): Promise<void>;
  /** Pause this game behind Checkpoint or not; null follows the setting. */
  /** How the second backup place is doing; null when there is none. */
  secondPlaceStatus(): Promise<SecondPlaceStatus | null>;
  /** Use a folder in `picked`, or stop using the second place. Deletes nothing. */
  setSecondPlace(picked: string | null): Promise<Settings>;
  copyToSecondPlace(): Promise<void>;
  onSecondPlace(cb: () => void): () => void;
  /** Open Checkpoint's uninstall window. */
  openUninstaller(): Promise<void>;
  setGamePause(gameKey: string, pause: boolean | null): Promise<void>;
  /** Console mode opened or closed: games are only paused behind it while it's on. */
  setConsoleMode(on: boolean): void;
  /** Sleep, restart or shut down the PC, or quit Checkpoint. Work going on is finished first. */
  power(action: PowerAction): Promise<void>;
  /** The wireless controller's battery, 0 (empty) to 3 (full); null when unknown or wired. */
  controllerBattery(): Promise<number | null>;
  listScreenshots(gameKey: string | null): Promise<Screenshot[]>;
  screenshotsFolder(gameKey: string | null): Promise<string>;
  screenshotUrl(gameKey: string | null, name: string, thumb?: boolean): string;
  onScreenshotSaved(cb: () => void): () => void;
}

export type PowerAction = 'sleep' | 'restart' | 'shutDown' | 'quit';

export type PadCombo = 'view+menu' | 'view+lb' | 'view+rb' | 'lb+rb' | 'off';

export interface GameTime {
  seconds: number;
  sessions: number;
  firstPlayed: string | null;
  lastPlayed: string | null;
}

export interface PlaySession {
  key: string;
  start: string;
  end: string;
}

export interface Playtime {
  games: Record<string, GameTime>;
  sessions: PlaySession[];
}

export interface Screenshot {
  name: string;
  path: string;
  taken: string;
  size: number;
}

export interface OverlayApi {
  toggle(): void;
  hide(restoreFocus?: boolean): void;
  /** Bring Checkpoint's main window forward and close the overlay. */
  openMain(gameKey?: string | null): void;
  /** The overlay opened; `frame` names the screen captured as it opened, if any. */
  onShown(cb: (frame: number | null) => void): () => void;
  /** The address of a captured screen, shown behind the overlay. */
  frameUrl(frame: number): string;
  onHidden(cb: () => void): () => void;
  /** The main window was asked to open a game from the overlay. */
  onOpenGame(cb: (key: string) => void): () => void;
  /** Save the screen as it was when the overlay opened. */
  screenshot(gameKey: string | null): Promise<Screenshot>;
}

export interface GameStorage {
  gameKey: string;
  title: string;
  versions: number;
  bytes: number;
}

export interface StorageReport {
  total: number;
  games: GameStorage[];
}
