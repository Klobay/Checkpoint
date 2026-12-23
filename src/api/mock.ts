// In-memory backend for browser previews and UI tests. Never used inside the app.
import type {
  SecondPlaceStatus,
  RemovedGame,
  UpdateInfo,
  UpdateProgress,
  BundleInfo,
  ActivityEntry,
  AppBackupInfo,
  BatchResult,
  BatchStep,
  SessionSaved,
  Api,
  BackupEntry,
  GameStatus,
  GameView,
  ImportPreview,
  LibraryPayload,
  Progress,
  RestorePlan,
  Settings,
  Playtime,
  Screenshot,
  Store,
} from './types';

const HOUR = 3600_000;
const now = Date.now();
const iso = (msAgo: number) => new Date(now - msAgo).toISOString();
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));

interface Seed {
  title: string;
  store: Store;
  steamId?: number;
  status: GameStatus;
  installDir?: string;
  roots?: string[];
  size?: number;
  files?: number;
  modified?: number;
  backups?: number[]; // ms ago
}

const U = 'C:\\Users\\Ana';
const seeds: Seed[] = [
  {
    title: 'Hollow Knight',
    store: 'steam',
    steamId: 367520,
    status: 'protected',
    installDir: 'D:\\SteamLibrary\\steamapps\\common\\Hollow Knight',
    roots: [`${U}\\AppData\\LocalLow\\Team Cherry\\Hollow Knight`],
    size: 1_240_000,
    files: 6,
    modified: 30 * HOUR,
    backups: [2 * HOUR, 26 * HOUR, 80 * HOUR],
  },
  {
    title: 'Celeste',
    store: 'steam',
    steamId: 504230,
    status: 'changed',
    installDir: 'C:\\Program Files (x86)\\Steam\\steamapps\\common\\Celeste',
    roots: ['C:\\Program Files (x86)\\Steam\\steamapps\\common\\Celeste\\Saves'],
    size: 88_000,
    files: 4,
    modified: 0.2 * HOUR,
    backups: [50 * HOUR],
  },
  {
    title: 'Hades',
    store: 'epic',
    status: 'protected',
    installDir: 'E:\\Epic Games\\Hades',
    roots: [`${U}\\Documents\\Saved Games\\Hades`],
    size: 3_400_000,
    files: 12,
    modified: 40 * HOUR,
    backups: [5 * HOUR],
  },
  {
    title: 'Stardew Valley',
    store: 'steam',
    steamId: 413150,
    status: 'neverBackedUp',
    installDir: 'D:\\SteamLibrary\\steamapps\\common\\Stardew Valley',
    roots: [`${U}\\AppData\\Roaming\\StardewValley\\Saves`],
    size: 2_100_000,
    files: 8,
    modified: 3 * HOUR,
  },
  {
    title: 'Elden Ring',
    store: 'steam',
    steamId: 1245620,
    status: 'changed',
    installDir: 'D:\\SteamLibrary\\steamapps\\common\\ELDEN RING',
    roots: [`${U}\\AppData\\Roaming\\EldenRing`],
    size: 28_500_000,
    files: 3,
    modified: 1 * HOUR,
    backups: [30 * HOUR, 200 * HOUR],
  },
  {
    title: 'Disco Elysium',
    store: 'gog',
    status: 'protected',
    installDir: 'E:\\GOG Games\\Disco Elysium',
    roots: [`${U}\\AppData\\LocalLow\\ZAUM Studio\\Disco Elysium\\SaveGames`],
    size: 41_000_000,
    files: 22,
    modified: 90 * HOUR,
    backups: [70 * HOUR],
  },
  {
    title: 'Outer Wilds',
    store: 'epic',
    status: 'protected',
    installDir: 'E:\\Epic Games\\OuterWilds',
    roots: [`${U}\\AppData\\LocalLow\\Mobius Digital\\Outer Wilds`],
    size: 120_000,
    files: 2,
    modified: 300 * HOUR,
    backups: [290 * HOUR],
  },
  {
    title: "Baldur's Gate 3",
    store: 'steam',
    steamId: 1086940,
    status: 'needsReview',
    installDir: 'D:\\SteamLibrary\\steamapps\\common\\Baldurs Gate 3',
    roots: [`${U}\\AppData\\Local\\Larian Studios\\Baldur's Gate 3\\PlayerProfiles`],
    size: 312_000_000,
    files: 64,
    modified: 0.5 * HOUR,
    backups: [20 * HOUR, 44 * HOUR, 100 * HOUR, 300 * HOUR],
  },
  {
    title: 'Dead Cells',
    store: 'steam',
    steamId: 588650,
    status: 'protected',
    installDir: 'C:\\Program Files (x86)\\Steam\\steamapps\\common\\Dead Cells',
    roots: ['C:\\Program Files (x86)\\Steam\\userdata'],
    size: 640_000,
    files: 5,
    modified: 12 * HOUR,
    backups: [11 * HOUR],
  },
  {
    title: 'Mass Effect Legendary Edition',
    store: 'ea',
    status: 'neverBackedUp',
    installDir: 'C:\\Program Files\\EA Games\\Mass Effect Legendary Edition',
    roots: [`${U}\\Documents\\BioWare\\Mass Effect Legendary Edition\\Save`],
    size: 54_000_000,
    files: 31,
    modified: 72 * HOUR,
  },
  {
    title: 'Halo: The Master Chief Collection',
    store: 'xbox',
    status: 'protected',
    installDir: 'C:\\XboxGames\\Halo The Master Chief Collection',
    roots: [`${U}\\AppData\\Local\\Packages\\Microsoft.Chelan_8wekyb3d8bbwe\\SystemAppData\\wgs`],
    size: 2_800_000,
    files: 9,
    modified: 150 * HOUR,
    backups: [140 * HOUR],
  },
  {
    title: 'Portal 2',
    store: 'savesonly',
    steamId: 620,
    status: 'neverBackedUp',
    roots: [`${U}\\Documents\\Portal 2\\SAVE`],
    size: 9_800_000,
    files: 14,
    modified: 900 * HOUR,
  },
  {
    title: 'Signal Drift',
    store: 'manual',
    status: 'protected',
    installDir: 'G:\\Games\\Signal Drift',
    roots: ['G:\\Games\\Signal Drift\\userdata'],
    size: 18_000,
    files: 1,
    modified: 60 * HOUR,
    backups: [58 * HOUR],
  },
  { title: 'Tiny Courier', store: 'steam', status: 'noSaves', installDir: 'D:\\SteamLibrary\\steamapps\\common\\Tiny Courier' },
  { title: 'The Elder Scrolls V: Skyrim Special Edition', store: 'savesonly', steamId: 489830, status: 'restorable', backups: [800 * HOUR] },
];

function keyOf(s: Seed) {
  return s.store === 'manual' ? `custom:${s.title.toLowerCase().replace(/\W+/g, '-')}` : s.title;
}

let backups: BackupEntry[] = [];
const games: GameView[] = seeds.map((s) => {
  const key = keyOf(s);
  (s.backups ?? []).forEach((ago, i) =>
    backups.push({
      id: `${key}-${i}`,
      gameKey: key,
      title: s.title,
      path: `${U}\\Documents\\Checkpoint\\Vault\\${key}\\backup-${i}.checkpoint`,
      created: iso(ago),
      size: Math.round((s.size ?? 4_000_000) * 0.42),
      fileCount: s.files ?? 4,
      label: i === 1 && s.title === "Baldur's Gate 3" ? 'Before Act 3' : null,
      pinned: i === 2 && s.title === "Baldur's Gate 3",
      pinnedUntil: null,
      kind: i === 0 && ago < 6 * HOUR ? 'scheduled' : 'manual',
      fingerprint: 'fp',
      machine: 'DESKTOP-ANA',
      slot: (s.title === 'Elden Ring' && i === 1) || (s.title === "Baldur's Gate 3" && i === 3) ? 'mid' : 'main',
      whilePlaying: i === 0 && s.title === 'Hades',
    }),
  );
  return {
    key,
    title: s.title,
    store: s.store,
    storeId: s.steamId ? String(s.steamId) : null,
    steamId: s.steamId ?? null,
    installed: !!s.installDir,
    installDir: s.installDir ?? null,
    hasArt: s.store !== 'manual',
    customCover: false,
    customBanner: false,
    roots: (s.roots ?? []).map((p) => ({ template: p.replace(U, '<home>'), path: p })),
    registryKeys: [],
    size: s.status === 'restorable' || s.status === 'noSaves' ? 0 : (s.size ?? 0),
    fileCount: s.status === 'restorable' || s.status === 'noSaves' ? 0 : (s.files ?? 0),
    lastModified: s.modified ? iso(s.modified) : null,
    lastBackup: s.backups?.length ? iso(Math.min(...s.backups)) : null,
    backupCount: s.backups?.length ?? 0,
    status: s.status,
    custom: s.store === 'manual',
    activeSave: 'Main save',
    saveCount: 1,
    canSwitch: s.store !== 'xbox',
    running: false,
    launch: s.store === 'xbox' || s.store === 'savesonly' || !s.installDir ? null : s.store === 'steam' || s.store === 'epic' ? 'url' : 'program',
    steamCloud: s.store === 'steam' && s.title === 'Elden Ring',
    lastPlayed:
      s.title === 'Hades'
        ? new Date(Date.now() - 3 * 3600_000).toISOString()
        : s.title === 'Elden Ring'
          ? new Date(Date.now() - 26 * 3600_000).toISOString()
          : null,
    playingSince: null,
    playtimeSecs: 0,
    favorite: s.title === 'Hades' || s.title === 'Elden Ring',
    pause: s.title === 'Elden Ring' ? false : null,
    ownCloud: s.store === 'ubisoft' || s.store === 'ea' || s.store === 'battlenet' || s.store === 'xbox',
    suggestions:
      s.title === 'Tiny Courier'
        ? [
            { path: `${U}\\AppData\\LocalLow\\Pocket Pigeon\\Tiny Courier`, reason: 'played', fileCount: 4, size: 182_000, lastModified: iso(2 * HOUR) },
            { path: `${U}\\Documents\\My Games\\TinyCourier`, reason: 'name', fileCount: 1, size: 2_400, lastModified: iso(30 * 24 * HOUR) },
          ]
        : [],
  };
});

// ---- Saves (slots) ----
interface MockSlot {
  id: string;
  name: string;
  created: string;
}
const slotState = new Map<string, { active: string; slots: MockSlot[] }>();
slotState.set('Elden Ring', {
  active: 'main',
  slots: [
    { id: 'main', name: 'Endgame', created: iso(900 * HOUR) },
    { id: 'mid', name: 'Mid-game', created: iso(600 * HOUR) },
  ],
});
slotState.set("Baldur's Gate 3", {
  active: 'mid',
  slots: [
    { id: 'main', name: 'Honour run', created: iso(900 * HOUR) },
    { id: 'mid', name: 'Tactician', created: iso(600 * HOUR) },
  ],
});
slotState.set('Halo: The Master Chief Collection', {
  active: 'main',
  slots: [
    { id: 'main', name: 'Main save', created: iso(900 * HOUR) },
    { id: 'mid', name: 'Legendary', created: iso(600 * HOUR) },
  ],
});
function slotsOf(key: string) {
  if (!slotState.has(key)) slotState.set(key, { active: 'main', slots: [{ id: 'main', name: 'Main save', created: iso(1000 * HOUR) }] });
  return slotState.get(key)!;
}
/** Games whose program is "running" in the preview, to show the refusal. */
const RUNNING = new Set(['Hades']);
backups.sort((a, b) => b.created.localeCompare(a.created));

const playtime: Playtime = { games: {}, sessions: [] };
function recordPlay(key: string, start: number, end: number) {
  const secs = Math.max(0, Math.round((end - start) / 1000));
  if (!secs) return;
  const g = (playtime.games[key] ??= { seconds: 0, sessions: 0, firstPlayed: null, lastPlayed: null });
  g.seconds += secs;
  g.sessions += 1;
  const s0 = new Date(start).toISOString();
  const e0 = new Date(end).toISOString();
  if (!g.firstPlayed || s0 < g.firstPlayed) g.firstPlayed = s0;
  if (!g.lastPlayed || e0 > g.lastPlayed) g.lastPlayed = e0;
  playtime.sessions.unshift({ key, start: s0, end: e0 });
  const view = games.find((x) => x.key === key);
  if (view) view.playtimeSecs = g.seconds;
}
[
  ['Hades', 3, 1.5],
  ['Elden Ring', 26, 2.6],
  ['Hollow Knight', 30, 0.8],
  ['Hades', 50, 1.2],
  ['Elden Ring', 75, 3.4],
  ["Baldur's Gate 3", 98, 4.1],
  ['Hades', 120, 0.6],
  ['Elden Ring', 160, 2.2],
  ['Hollow Knight', 300, 1.9],
]
  .sort((a, b) => (b[1] as number) - (a[1] as number))
  .forEach(([title, agoH, hours]) => {
    const key = games.find((g) => g.title === title)?.key;
    if (!key) return;
    const end = Date.now() - (agoH as number) * HOUR;
    recordPlay(key, end - (hours as number) * HOUR, end);
  });
const shots = new Map<string, Screenshot[]>();
function shotSvg(name: string) {
  const hue = [...name].reduce((h, c) => (h * 31 + c.charCodeAt(0)) % 360, 7);
  const svg = `<svg xmlns='http://www.w3.org/2000/svg' width='1600' height='900'><defs><linearGradient id='g' x1='0' y1='0' x2='1' y2='1'><stop offset='0' stop-color='hsl(${hue} 45% 32%)'/><stop offset='1' stop-color='hsl(${(hue + 50) % 360} 40% 12%)'/></linearGradient></defs><rect width='1600' height='900' fill='url(#g)'/><circle cx='1200' cy='260' r='120' fill='hsl(${hue} 70% 70% / .35)'/></svg>`;
  return `data:image/svg+xml;utf8,${encodeURIComponent(svg)}`;
}

let autostart = false;
let second: SecondPlaceStatus | null = null;
const secondSubs = new Set<() => void>();
const copySecond = () => {
  if (!second) return;
  const tick = (waiting: number) => {
    if (!second) return;
    second = { ...second, waiting, copying: waiting > 0, lastCopied: waiting ? second.lastCopied : new Date().toISOString() };
    secondSubs.forEach((f) => f());
    if (waiting) window.setTimeout(() => tick(waiting - 1), 120);
  };
  tick(24);
};
let settings: Settings = {
  secondDir: null,
  vaultDir: null,
  scanRoots: ['G:\\Games'],
  scheduleHours: 6,
  playBackupMinutes: 15,
  retention: 5,
  downloadArt: true,
  backupDir: null,
  autoUpdateCheck: true,
  startConsole: false,
  consoleSounds: true,
  consoleVolume: 70,
  consoleVibration: true,
  consoleClock: true,
  consoleDim: true,
  overlayEnabled: true,
  overlayShortcut: 'Shift+F1',
  overlayPad: 'view+menu',
  pauseGames: true,
  lastSeenVersion: '',
  tray: false,
  manifestChecked: iso(40 * HOUR),
  manifestEtag: null,
};

let activity: ActivityEntry[] = [
  { id: 'a1', at: iso(0.1 * HOUR), kind: 'scan', title: 'Library scanned', detail: '15 games found, 13 with saves', ok: true },
  { id: 'a2', at: iso(2 * HOUR), kind: 'backup', title: 'Hollow Knight backed up', detail: '6 files · 520.8 KB', ok: true },
  { id: 'a3', at: iso(5 * HOUR), kind: 'backup', title: 'Hades backed up', detail: '12 files · 1.4 MB', ok: true },
  {
    id: 'a4',
    at: iso(9 * HOUR),
    kind: 'error',
    title: 'Backup of Elden Ring failed',
    detail:
      "Couldn't read ER0000.sl2. Another program has the file open, such as the game or OneDrive. Close it, wait for syncing to finish, then try again. Details: The process cannot access the file because it is being used by another process. (os error 32)",
    ok: false,
  },
  { id: 'a5', at: iso(11 * HOUR), kind: 'backup', title: 'Dead Cells backed up', detail: '5 files · 268.8 KB', ok: true },
  { id: 'a6', at: iso(30 * HOUR), kind: 'restore', title: 'Celeste restored', detail: '4 files written, 0 unchanged', ok: true },
  { id: 'a7', at: iso(31 * HOUR), kind: 'import', title: 'Celeste backup added', detail: 'E:\\USB\\celeste-20261201.checkpoint', ok: true },
];

const progressSubs = new Set<(p: Progress) => void>();
const librarySubs = new Set<() => void>();
const batchSubs = new Set<(s: BatchStep) => void>();
const sessionSubs = new Set<(s: SessionSaved) => void>();
const shotSubs = new Set<() => void>();
/** Programs picked for games that start from their folder (browser preview). */
const programs = new Map<string, string>();
const candidatesOf = (g: GameView) => [`${g.installDir}\\${g.title.replace(/\W+/g, '')}.exe`, `${g.installDir}\\Launcher.exe`];
let appBackups: AppBackupInfo[] = [
  { path: `${U}\\Documents\\Checkpoint\\Vault\\_checkpoint\\settings-old.json`, created: iso(52 * HOUR), machine: 'DESKTOP-ANA', customCount: 1 },
];
const emit = (p: Progress) => progressSubs.forEach((cb) => cb(p));
const libraryChanged = () => librarySubs.forEach((cb) => cb());
const log = (e: Omit<ActivityEntry, 'id' | 'at'>) => {
  activity = [{ ...e, id: Math.random().toString(36).slice(2), at: new Date().toISOString() }, ...activity];
};

const removed: (RemovedGame & { game: GameView })[] = [];
const bundles = new Map<string, BundleInfo>();
const MOCK_UPDATE: UpdateInfo = {
  version: '0.2.0',
  notes: 'Covers for more games, a clearer Installed tab, and backup files.',
  date: new Date().toISOString(),
  portable: false,
};
let mockUpdate: UpdateInfo | null = null;
const updateSubs = new Set<(u: UpdateInfo) => void>();
const updateProgressSubs = new Set<(p: UpdateProgress) => void>();
// Like the app: look for an update a few seconds after starting.
setTimeout(() => {
  if (settings.autoUpdateCheck) {
    mockUpdate = MOCK_UPDATE;
    updateSubs.forEach((cb) => cb(MOCK_UPDATE));
  }
}, 2500);

function payload(): LibraryPayload {
  for (const g of games) {
    const list = backups.filter((b) => b.gameKey === g.key);
    g.backupCount = list.length;
    g.lastBackup = list.find((b) => b.slot === slotsOf(g.key).active)?.created ?? null;
    if (g.status === 'noSaves' && list.length) g.status = 'restorable';
    const st = slotsOf(g.key);
    g.activeSave = st.slots.find((x) => x.id === st.active)?.name ?? 'Main save';
    g.saveCount = st.slots.length;
  }
  return {
    games: [...games].sort((a, b) => a.title.localeCompare(b.title)),
    scannedAt: new Date(now - 5 * 60_000).toISOString(),
    vaultDir: settings.vaultDir ?? `${U}\\Documents\\Checkpoint\\Vault`,
    vaultBytes: backups.reduce((n, b) => n + b.size, 0),
    vaultError: null,
  };
}

// ---- Procedural cover art (stand-in for real game art in previews) ----
function hash(s: string) {
  let h = 2166136261;
  for (const c of s) h = Math.imul(h ^ c.charCodeAt(0), 16777619);
  return h >>> 0;
}
const esc = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/'/g, '&#39;');

/** A logo for the preview: the game's name as artwork, on a transparent background. */
export function mockLogo(title: string): string {
  const hue = hash(title) % 360;
  const words = title.toUpperCase();
  const svg = `<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 ${words.length * 88} 150'>
<text x='0' y='115' font-family='Georgia, serif' font-weight='700' font-size='110' letter-spacing='4' fill='hsl(${hue} 70% 82%)' stroke='hsl(${hue} 50% 20%)' stroke-width='3' paint-order='stroke'>${esc(words)}</text></svg>`;
  return `data:image/svg+xml;utf8,${encodeURIComponent(svg)}`;
}

/** A wide landscape for the preview's banners, in the cover's colours, with no text. */
export function mockBanner(title: string): string {
  const h = hash(title);
  const hue = h % 360;
  const hue2 = (hue + 30 + (h % 90)) % 360;
  const ridge = (y: number, amp: number, seed: number) => {
    let d = `M0 ${y}`;
    for (let x = 0; x <= 1920; x += 120) d += ` L${x} ${y - ((hash(title + seed + x) % amp) as number)}`;
    return d + ' L1920 620 L0 620 Z';
  };
  const svg = `<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 1920 620' preserveAspectRatio='xMidYMid slice'>
<defs><linearGradient id='g' x1='0' y1='0' x2='0' y2='1'><stop offset='0' stop-color='hsl(${hue} 40% 26%)'/><stop offset='1' stop-color='hsl(${hue2} 30% 9%)'/></linearGradient></defs>
<rect width='1920' height='620' fill='url(#g)'/>
<circle cx='${1100 + (h % 500)}' cy='${200 + (h % 120)}' r='${120 + (h % 60)}' fill='hsl(${hue2} 60% 64%)' opacity='.5'/>
<path d='${ridge(380, 140, 1)}' fill='hsl(${hue} 25% 17%)'/>
<path d='${ridge(470, 110, 2)}' fill='hsl(${hue2} 22% 12%)'/>
<path d='${ridge(560, 70, 3)}' fill='hsl(${hue} 18% 7%)'/></svg>`;
  return `data:image/svg+xml;utf8,${encodeURIComponent(svg)}`;
}

export function mockCover(title: string): string {
  const h = hash(title);
  const hue = h % 360;
  const hue2 = (hue + 30 + (h % 90)) % 360;
  const sun = 180 + (h % 240);
  const words = title.split(' ');
  const lines: string[] = [];
  for (const w of words) {
    const last = lines[lines.length - 1];
    if (last && (last + ' ' + w).length <= 14) lines[lines.length - 1] = last + ' ' + w;
    else lines.push(w);
  }
  const text = lines
    .slice(0, 3)
    .map(
      (l, i) =>
        `<text x='48' y='${780 - (Math.min(lines.length, 3) - 1 - i) * 64}' font-family='Inter,sans-serif' font-weight='800' font-size='56' fill='#f5f5f5' letter-spacing='-1'>${esc(l)}</text>`,
    )
    .join('');
  const ridge = (y: number, amp: number, seed: number) => {
    let d = `M0 ${y}`;
    for (let x = 0; x <= 600; x += 60) d += ` L${x} ${y - ((hash(title + seed + x) % amp) as number)}`;
    return d + ' L600 900 L0 900 Z';
  };
  const svg = `<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 600 900'>
<defs><linearGradient id='g' x1='0' y1='0' x2='0' y2='1'><stop offset='0' stop-color='hsl(${hue} 35% 22%)'/><stop offset='1' stop-color='hsl(${hue2} 30% 8%)'/></linearGradient>
<linearGradient id='f' x1='0' y1='0' x2='0' y2='1'><stop offset='0.55' stop-color='#000' stop-opacity='0'/><stop offset='1' stop-color='#000' stop-opacity='.75'/></linearGradient></defs>
<rect width='600' height='900' fill='url(#g)'/>
<circle cx='${sun + 40}' cy='${220 + (h % 140)}' r='${90 + (h % 70)}' fill='hsl(${hue2} 55% 62%)' opacity='.55'/>
<path d='${ridge(560, 120, 1)}' fill='hsl(${hue} 25% 16%)'/>
<path d='${ridge(650, 90, 2)}' fill='hsl(${hue2} 20% 11%)'/>
<path d='${ridge(740, 60, 3)}' fill='hsl(${hue} 18% 7%)'/>
<rect width='600' height='900' fill='url(#f)'/>${text}</svg>`;
  return `data:image/svg+xml;utf8,${encodeURIComponent(svg)}`;
}

export function createMockApi(): Api {
  let overlayVisible = new URLSearchParams(window.location.search).has('overlay');
  const overlayShown = new Set<(frame: number | null) => void>();
  const overlayHidden = new Set<() => void>();
  const sessionEnd = new Map<string, number>();
  /** The preview game closed: store the progress, like the app does. */
  async function endSession(key: string) {
    const g = games.find((x) => x.key === key)!;
    sessionEnd.delete(key);
    if (g.playingSince) recordPlay(key, Date.parse(g.playingSince), Date.now());
    g.running = false;
    g.playingSince = null;
    g.lastPlayed = new Date().toISOString();
    g.status = 'changed';
    await storeBackup(key);
    sessionSubs.forEach((cb) => cb({ title: g.title, save: g.activeSave }));
  }
  async function storeBackup(key: string, label: string | null = null): Promise<BackupEntry> {
    const g = games.find((x) => x.key === key)!;
    if (g.status === 'needsReview')
      throw new Error(
        `Checkpoint found files in ${g.title}'s save folder that it can't match to one of your saves. Choose which save they belong to (at the top of ${g.title}'s page), then try again.`,
      );
    for (let i = 1; i <= 5; i++) {
      emit({ op: 'backup', done: i, total: 5, label: g.title });
      await wait(140);
    }
    const e: BackupEntry = {
      id: Math.random().toString(36).slice(2),
      gameKey: key,
      title: g.title,
      path: `${U}\\Documents\\Checkpoint\\Vault\\${key}\\new.checkpoint`,
      created: new Date().toISOString(),
      size: Math.round(g.size * 0.42),
      fileCount: g.fileCount,
      label,
      pinned: false,
      pinnedUntil: null,
      kind: 'manual',
      fingerprint: 'fp',
      machine: 'DESKTOP-ANA',
      slot: slotsOf(key).active,
      whilePlaying: false,
    };
    backups = [e, ...backups];
    g.status = 'protected';
    log({ kind: 'backup', title: `${g.title} backed up`, detail: `${g.fileCount} files`, ok: true });
    libraryChanged();
    return e;
  }

  const api: Api = {
    async getLibrary() {
      await wait(150);
      return payload();
    },
    async scan() {
      const stages = ['Looking for installed games', 'Finding save files', 'Checking for saves of uninstalled games'];
      for (let i = 0; i < stages.length; i++) {
        emit({ op: 'scan', done: i + 1, total: 3, label: stages[i] });
        await wait(450);
      }
      emit({ op: 'scan', done: 3, total: 3, label: 'Done' });
      log({ kind: 'scan', title: 'Library scanned', detail: `${games.length} games found`, ok: true });
      return payload();
    },
    async backupGame(key, label = null) {
      if (games.find((x) => x.key === key)?.status === 'protected') return null;
      return storeBackup(key, label);
    },
    async playGame(key, program = null) {
      const g = games.find((x) => x.key === key)!;
      if (!g.launch) throw new Error(`Checkpoint can't start ${g.title}.`);
      if (g.running) throw new Error(`${g.title} is already running.`);
      if (program) programs.set(key, program);
      if (g.launch === 'program' && !programs.has(key)) return { kind: 'pick', candidates: candidatesOf(g) };
      if (g.status === 'needsReview')
        return {
          kind: 'review',
          message: `Checkpoint found files in ${g.title}'s save folder that it can't match to one of your saves. Choose which save they belong to (at the top of ${g.title}'s page), then try again.`,
        };
      // The preview "plays" for a few seconds, then stores the progress.
      setTimeout(() => {
        g.running = true;
        g.playingSince = new Date().toISOString();
        libraryChanged();
      }, 1500);
      sessionEnd.set(
        key,
        window.setTimeout(() => endSession(key), 9000),
      );
      return { kind: 'launched' };
    },
    async stopGame(key) {
      const g = games.find((x) => x.key === key)!;
      if (!g.running) return 0;
      window.clearTimeout(sessionEnd.get(key));
      setTimeout(() => endSession(key), 600);
      return 1;
    },
    async focusGame(key) {
      return games.find((x) => x.key === key)?.running ?? false;
    },
    async programCandidates(key) {
      return candidatesOf(games.find((x) => x.key === key)!);
    },
    async chosenProgram(key) {
      return programs.get(key) ?? null;
    },
    async setProgram(key, program) {
      programs.set(key, program);
    },
    async backupAllChanged() {
      const out: BackupEntry[] = [];
      for (const g of games.filter((x) => x.status === 'changed' || x.status === 'neverBackedUp')) out.push(await storeBackup(g.key));
      return out;
    },
    async backupGames(keys, includeSettings, dest) {
      const out: BatchResult = { backedUp: [], failed: [], settings: null, settingsError: null, file: null, fileError: null };
      for (const [i, key] of keys.entries()) {
        const g = games.find((x) => x.key === key);
        batchSubs.forEach((cb) => cb({ index: i + 1, total: keys.length, title: g?.title ?? key }));
        try {
          out.backedUp.push(await storeBackup(key));
        } catch (e) {
          out.failed.push({ key, title: g?.title ?? key, error: e instanceof Error ? e.message : String(e) });
        }
      }
      if (includeSettings) {
        await wait(200);
        const info: AppBackupInfo = {
          path: `${U}\\Documents\\Checkpoint\\Vault\\_checkpoint\\settings-${Date.now()}.json`,
          created: new Date().toISOString(),
          machine: 'DESKTOP-ANA',
          customCount: games.filter((g) => g.custom).length,
        };
        appBackups = [info, ...appBackups].slice(0, 10);
        out.settings = info;
        log({ kind: 'backup', title: 'Checkpoint settings backed up', detail: 'settings and added games', ok: true });
      }
      if (dest) {
        await wait(300);
        out.file = dest;
        settings.backupDir = dest.slice(0, dest.lastIndexOf('\\'));
        bundles.set(dest, {
          format: 1,
          app: 'Checkpoint 0.1.0',
          created: new Date().toISOString(),
          machine: 'DESKTOP-ANA',
          games: out.backedUp.map((b) => ({
            key: b.gameKey,
            title: b.title,
            file: `games/${b.title.toLowerCase().replace(/[^a-z0-9]+/g, '-')}.checkpoint`,
            created: b.created,
            size: b.size,
            fileCount: b.fileCount,
          })),
          hasSettings: includeSettings,
        });
        log({ kind: 'backup', title: 'Backup file saved', detail: `${out.backedUp.length} games · ${dest}`, ok: true });
      }
      libraryChanged();
      return out;
    },
    async defaultBackupFile() {
      const day = new Date().toISOString().slice(0, 10);
      return `${settings.backupDir ?? `${U}\\Documents\\Checkpoint\\Backups`}\\Checkpoint backup ${day}.checkpoint`;
    },
    async inspectBundle(path) {
      await wait(150);
      if (bundles.has(path)) return bundles.get(path)!;
      if (!/backup/i.test(path)) return null;
      const picks = games.filter((g) => g.backupCount > 0).slice(0, 4);
      return {
        format: 1,
        app: 'Checkpoint 0.1.0',
        created: new Date(Date.now() - 86_400_000 * 3).toISOString(),
        machine: 'OLD-LAPTOP',
        games: picks.map((g) => ({
          key: g.key,
          title: g.title,
          file: `games/${g.key}.checkpoint`,
          created: new Date(Date.now() - 86_400_000 * 3).toISOString(),
          size: g.size,
          fileCount: g.fileCount,
        })),
        hasSettings: true,
      };
    },
    async extractBundleGame(_path, file) {
      await wait(200);
      const key = file.replace(/^games\//, '').replace(/\.checkpoint$/, '');
      return `${U}\\AppData\\Local\\Temp\\Checkpoint\\${key}.checkpoint`;
    },
    async restoreBundleSettings() {
      await wait(400);
      log({ kind: 'restore', title: 'Checkpoint settings restored', detail: 'From a backup file made on OLD-LAPTOP', ok: true });
      return payload();
    },
    async listAppBackups() {
      await wait(60);
      return appBackups;
    },
    async restoreAppBackup(path) {
      const b = appBackups.find((x) => x.path === path);
      if (!b) throw new Error("That settings backup isn't in your backups folder. Pick one from the list.");
      await wait(500);
      log({ kind: 'restore', title: 'Checkpoint settings restored', detail: `From ${b.machine}`, ok: true });
      libraryChanged();
      return payload();
    },
    async listBackups(gameKey = null) {
      await wait(60);
      return backups.filter((b) => !gameKey || b.gameKey === gameKey);
    },
    async setBackupLabel(id, label) {
      const b = backups.find((x) => x.id === id)!;
      b.label = label?.trim() || null;
      libraryChanged();
      return { ...b };
    },
    async setBackupPinned(id, pinned) {
      const b = backups.find((x) => x.id === id)!;
      b.pinned = pinned;
      libraryChanged();
      return { ...b };
    },
    async deleteBackup(id) {
      backups = backups.filter((b) => b.id !== id);
      libraryChanged();
    },
    async exportBackup(_id, dest) {
      await wait(300);
      return dest;
    },
    async inspectArchive(path) {
      await wait(500);
      if (!path.endsWith('.checkpoint')) throw new Error(`${path} is not a Checkpoint file.`);
      const fromVault = backups.find((b) => b.path === path);
      const g = games.find((x) => x.key === (fromVault?.gameKey ?? 'Hollow Knight'))!;
      const p: ImportPreview = {
        path,
        title: g.title,
        archiveKey: g.key,
        matchedKey: g.key,
        matchedBy: g.steamId ? 'steam' : 'key',
        installed: g.installed,
        installDir: g.installDir,
        steamId: g.steamId,
        label: fromVault?.label ?? 'Before the final boss',
        created: fromVault?.created ?? iso(400 * HOUR),
        machine: 'OLD-LAPTOP',
        fileCount: 6,
        size: 1_240_000,
        roots: g.roots.map((r) => r.template),
        hasRegistry: false,
        inVault: !!fromVault,
      };
      return p;
    },
    async importArchive(path) {
      await wait(300);
      const p = await api.inspectArchive(path);
      const e: BackupEntry = {
        ...backups[0],
        id: Math.random().toString(36).slice(2),
        gameKey: p.matchedKey ?? p.archiveKey,
        title: p.title,
        path,
        created: p.created,
        kind: 'imported',
        label: p.label,
        pinned: false,
        machine: p.machine,
      };
      backups = [...backups, e].sort((a, b) => b.created.localeCompare(a.created));
      libraryChanged();
      return e;
    },
    async planRestore(archive, gameKey, overrides) {
      await wait(400);
      const fromVault = backups.find((b) => b.path === archive);
      const key = gameKey ?? fromVault?.gameKey ?? 'Hollow Knight';
      const g = games.find((x) => x.key === key)!;
      const base = g.roots[0]?.path ?? null;
      const target = overrides[0] ?? (g.title.startsWith('The Elder Scrolls') ? null : (base ?? `${U}\\AppData\\LocalLow\\Team Cherry\\Hollow Knight`));
      const mk = (rel: string, status: RestorePlan['items'][number]['status'], size: number, diskAgo: number | null) => ({
        root: 0,
        rel,
        targetRel: rel,
        status,
        archiveSize: size,
        archiveModified: iso(400 * HOUR),
        diskSize: diskAgo === null ? null : size + 120,
        diskModified: diskAgo === null ? null : iso(diskAgo),
      });
      const items = target
        ? [
            mk('user1.dat', 'diskNewer', 402_112, 3 * HOUR),
            mk('user2.dat', 'diskOlder', 210_000, 900 * HOUR),
            mk('user1.dat.bak', 'identical', 402_000, 400 * HOUR),
            mk('user3.dat', 'new', 188_400, null),
            mk('shared.dat', 'identical', 1_024, 400 * HOUR),
            mk('user4.dat', 'new', 37_888, null),
          ]
        : [mk('Saves/quicksave.ess', 'new', 9_000_000, null), mk('Saves/autosave1.ess', 'new', 8_800_000, null)];
      return {
        archive,
        game: { key: g.key, title: g.title, steam: g.steamId },
        label: fromVault?.label ?? 'Before the final boss',
        created: fromVault?.created ?? iso(400 * HOUR),
        sourceMachine: fromVault?.machine ?? 'OLD-LAPTOP',
        roots: [
          {
            template: g.roots[0]?.template ?? '<winDocuments>/My Games/Skyrim Special Edition',
            original: 'C:\\Users\\old\\...',
            target,
            overridden: !!overrides[0],
          },
        ],
        items,
        overwrites: items.filter((i) => ['diskNewer', 'diskOlder', 'different'].includes(i.status)).length,
        hasRegistry: false,
        extras: target ? [{ template: g.roots[0]?.template ?? target, folder: target, rel: 'user5.dat', size: 41_200, modified: iso(3 * HOUR) }] : [],
        clearExtras: !!fromVault,
      };
    },
    async applyRestore(plan, safety) {
      const todo = plan.items.length;
      for (let i = 1; i <= todo; i++) {
        emit({ op: 'restore', done: i, total: todo, label: plan.game.title });
        await wait(180);
      }
      const written = plan.items.filter((i) => i.status !== 'identical').length;
      log({ kind: 'restore', title: `${plan.game.title} restored`, detail: `${written} files written`, ok: true });
      const g = games.find((x) => x.key === plan.game.key);
      if (g) g.status = 'protected';
      const safetyBackup: BackupEntry | null =
        safety || plan.overwrites > 0
          ? {
              ...backups[0],
              id: 'safety-' + Date.now(),
              gameKey: plan.game.key,
              title: plan.game.title,
              kind: 'safety',
              label: 'Before restoring',
              created: new Date().toISOString(),
              pinnedUntil: iso(-30 * 24 * HOUR),
            }
          : null;
      if (safetyBackup) backups = [safetyBackup, ...backups];
      libraryChanged();
      const removed = plan.clearExtras ? plan.extras.length : 0;
      return { gameKey: plan.game.key, written, skipped: plan.items.length - written, removed, failed: null, putBack: false, safetyBackup, created: [] };
    },
    async undoRestore() {
      await wait(500);
      log({ kind: 'restore', title: 'Restore undone', detail: 'Your previous saves are back.', ok: true });
      libraryChanged();
    },
    async addCustomGame(title, saveDirs, installDir) {
      await wait(300);
      games.push({
        key: `custom:${title}`,
        title,
        store: 'manual',
        storeId: null,
        steamId: null,
        installed: !!installDir,
        installDir,
        hasArt: false,
        customCover: false,
        customBanner: false,
        roots: saveDirs.map((p) => ({ template: p, path: p })),
        registryKeys: [],
        size: 12_000,
        fileCount: 2,
        lastModified: new Date().toISOString(),
        lastBackup: null,
        backupCount: 0,
        status: 'neverBackedUp',
        custom: true,
        activeSave: 'Main save',
        saveCount: 1,
        canSwitch: true,
        running: false,
        launch: installDir ? 'program' : null,
        steamCloud: false,
        lastPlayed: null,
        playingSince: null,
        playtimeSecs: 0,
        favorite: false,
        pause: null,
        ownCloud: false,
        suggestions: [],
      });
      return payload();
    },
    async useSaveFolder(key, path) {
      await wait(250);
      const g = games.find((x) => x.key === key)!;
      const s = g.suggestions.find((x) => x.path === path);
      g.roots.push({ template: path.replace(U, '<home>'), path });
      g.suggestions = [];
      g.fileCount = s?.fileCount ?? 1;
      g.size = s?.size ?? 0;
      g.lastModified = s?.lastModified ?? new Date().toISOString();
      g.status = 'neverBackedUp';
      log({ kind: 'scan', title: `Save folder added to ${g.title}`, detail: path, ok: true });
      return payload();
    },
    async rejectSaveFolder(key, path) {
      const g = games.find((x) => x.key === key)!;
      g.suggestions = g.suggestions.filter((x) => x.path !== path);
      return payload();
    },
    async removeCustomGame(key) {
      const i = games.findIndex((g) => g.key === key);
      if (i >= 0) games.splice(i, 1);
      return payload();
    },
    async removeGame(key, permanent) {
      await wait(250);
      const i = games.findIndex((g) => g.key === key);
      if (i >= 0) {
        const [g] = games.splice(i, 1);
        removed.unshift({ key, title: g.title, permanent, at: new Date().toISOString(), game: g });
        log({
          kind: 'scan',
          title: `${g.title} removed`,
          detail: permanent ? 'Removed permanently. Saves and backups kept.' : 'Removed. Saves and backups kept.',
          ok: true,
        });
      }
      return payload();
    },
    async listRemoved() {
      return removed.map(({ game: _g, ...r }) => r);
    },
    async restoreRemoved(key) {
      await wait(300);
      const i = removed.findIndex((r) => r.key === key);
      if (i >= 0) {
        games.push(removed[i].game);
        games.sort((a, b) => a.title.localeCompare(b.title));
        removed.splice(i, 1);
      }
      return payload();
    },
    async searchManifest(q) {
      const all = [
        'Hollow Knight',
        'Hollow Knight: Silksong',
        'Hades',
        'Hades II',
        'Half-Life 2',
        'Halo Infinite',
        'Celeste',
        'Cuphead',
        'Control',
        'Cult of the Lamb',
      ];
      return all.filter((t) => t.toLowerCase().includes(q.toLowerCase())).slice(0, 8);
    },
    async getSettings() {
      return { ...settings };
    },
    async saveSettings(s) {
      settings = { ...s };
      return { ...settings };
    },
    async getActivity() {
      return activity;
    },
    async openPath() {},
    async markVersionSeen(version) {
      settings = { ...settings, lastSeenVersion: version };
    },
    async appInfo() {
      return {
        version: '1.0.0',
        manifestGames: 21383,
        manifestSource: 'bundled',
        manifestChecked: settings.manifestChecked,
        dataDir: `${U}\\AppData\\Roaming\\app.checkpoint.desktop`,
        machine: 'DESKTOP-ANA',
        canUninstall: true,
      };
    },
    async updateManifest() {
      await wait(1200);
      settings.manifestChecked = new Date().toISOString();
      return 21402;
    },
    async listSaves(gameKey) {
      await wait(60);
      const st = slotsOf(gameKey);
      const views = st.slots.map((sl) => {
        const mine = backups.filter((b) => b.gameKey === gameKey && b.slot === sl.id && b.kind !== 'safety');
        return {
          ...sl,
          active: sl.id === st.active,
          updated: mine[0]?.created ?? null,
          size: mine[0]?.size ?? 0,
          versions: mine.length,
          latestId: mine[0]?.id ?? null,
        };
      });
      return views.sort((a, b) => Number(b.active) - Number(a.active));
    },
    async createSave(gameKey, name, source) {
      const g = games.find((x) => x.key === gameKey)!;
      const clean = name.trim();
      if (!clean) throw new Error('Give the save a name.');
      if (source.kind === 'files' && source.paths.some((p) => p.toLowerCase().endsWith('.txt')))
        throw new Error("None of these files look like this game's saves.");
      const slot = { id: Math.random().toString(36).slice(2, 10), name: clean, created: new Date().toISOString() };
      for (let i = 1; i <= 4; i++) {
        emit({ op: 'backup', done: i, total: 4, label: clean });
        await wait(120);
      }
      slotsOf(gameKey).slots.push(slot);
      backups = [
        {
          id: Math.random().toString(36).slice(2),
          gameKey,
          title: g.title,
          path: `${U}\\Documents\\Checkpoint\\Vault\\${gameKey}\\${slot.id}.checkpoint`,
          created: new Date().toISOString(),
          size: Math.round((g.size || 2_000_000) * 0.42),
          fileCount: g.fileCount || 3,
          label: source.kind === 'files' ? 'Added from files' : null,
          pinned: false,
          pinnedUntil: null,
          kind: source.kind === 'current' ? 'manual' : 'imported',
          fingerprint: 'fp2',
          machine: 'DESKTOP-ANA',
          slot: slot.id,
          whilePlaying: false,
        },
        ...backups,
      ];
      libraryChanged();
      return slot;
    },
    async renameSave(gameKey, saveId, name) {
      const sl = slotsOf(gameKey).slots.find((x) => x.id === saveId);
      if (!sl) throw new Error('That save no longer exists.');
      if (!name.trim()) throw new Error('Give the save a name.');
      sl.name = name.trim();
      libraryChanged();
    },
    async deleteSave(gameKey, saveId) {
      const st = slotsOf(gameKey);
      if (st.active === saveId) throw new Error("This is the save you're playing now. Switch to another save before deleting it.");
      st.slots = st.slots.filter((x) => x.id !== saveId);
      backups = backups.filter((b) => !(b.gameKey === gameKey && b.slot === saveId));
      libraryChanged();
    },
    async switchSave(gameKey, saveId) {
      const g = games.find((x) => x.key === gameKey)!;
      const st = slotsOf(gameKey);
      const to = st.slots.find((x) => x.id === saveId)!;
      if (!g.canSwitch)
        throw new Error(
          `Switching saves isn't available for ${g.title}. Xbox app games keep their saves in a protected place that Checkpoint can't swap safely. Backups still work.`,
        );
      if (g.status === 'needsReview')
        throw new Error(
          `Checkpoint found files in ${g.title}'s save folder that it can't match to one of your saves. Choose which save they belong to (at the top of ${g.title}'s page), then try again.`,
        );
      if (RUNNING.has(g.title)) throw new Error(`${g.title} is running (${g.title}.exe). Close the game, then switch.`);
      if (!backups.some((b) => b.gameKey === gameKey && b.slot === saveId)) throw new Error(`${to.name} has no saved files yet.`);
      const from = st.active;
      for (let i = 1; i <= 6; i++) {
        emit({ op: 'switch', done: i, total: 6, label: g.title });
        await wait(110);
      }
      st.active = saveId;
      g.status = 'protected';
      log({ kind: 'restore', title: `${g.title} switched to ${to.name}`, detail: 'Previous progress kept', ok: true });
      libraryChanged();
      return { from, to: saveId, written: 3, skipped: 0, removed: 1, savedProgress: null };
    },
    async resolveReview(gameKey, choice) {
      const g = games.find((x) => x.key === gameKey)!;
      const st = slotsOf(gameKey);
      let id: string;
      if (choice.kind === 'new') {
        if (!choice.name.trim()) throw new Error('Give the save a name.');
        id = Math.random().toString(36).slice(2, 10);
        st.slots.push({ id, name: choice.name.trim(), created: new Date().toISOString() });
      } else id = choice.id;
      await wait(400);
      const name = st.slots.find((x) => x.id === id)!.name;
      backups = [
        {
          id: Math.random().toString(36).slice(2),
          gameKey,
          title: g.title,
          path: `${U}\\Documents\\Checkpoint\\Vault\\${gameKey}\\${id}-found.checkpoint`,
          created: new Date().toISOString(),
          size: Math.round((g.size || 2_000_000) * 0.42),
          fileCount: g.fileCount || 3,
          label: 'Found in the save folder',
          pinned: false,
          pinnedUntil: null,
          kind: 'manual',
          fingerprint: 'fp3',
          machine: 'DESKTOP-ANA',
          slot: id,
          whilePlaying: false,
        },
        ...backups,
      ];
      st.active = id;
      g.status = 'protected';
      log({ kind: 'backup', title: `${g.title}: kept as ${name}`, detail: 'Files found in the save folder', ok: true });
      libraryChanged();
      return name;
    },
    async startupArchive() {
      return null;
    },
    onOpenArchive() {
      return () => {};
    },
    async startedHidden() {
      return false;
    },
    onMainShown() {
      return () => {};
    },
    async getAutostart() {
      return autostart;
    },
    async setAutostart(on) {
      autostart = on;
      if (on) settings = { ...settings, tray: true };
      return autostart;
    },
    artUrl(key) {
      const g = games.find((x) => x.key === key);
      if (g?.customCover) return mockCover(`${g.title} ★`);
      return g && g.hasArt ? mockCover(g.title) : 'data:,missing';
    },
    bannerUrl(key) {
      const g = games.find((x) => x.key === key);
      if (g?.customBanner) return mockBanner(`${g.title} ★`);
      return g && g.hasArt ? mockBanner(g.title) : 'data:,missing';
    },
    logoUrl(key) {
      const g = games.find((x) => x.key === key);
      // Some games have no logo anywhere: only their name shows.
      return g && g.hasArt && hash(g.title) % 4 !== 0 ? mockLogo(g.title) : 'data:,missing';
    },
    async setCover(key, _path, banner = false) {
      await wait(200);
      const g = games.find((x) => x.key === key);
      if (g && banner) g.customBanner = true;
      else if (g) g.customCover = true;
      libraryChanged();
      return payload();
    },
    async resetCover(key, banner = false) {
      await wait(200);
      const g = games.find((x) => x.key === key);
      if (g && banner) g.customBanner = false;
      else if (g) g.customCover = false;
      libraryChanged();
      return payload();
    },
    async pickImage() {
      return `${U}\\Pictures\\cover.png`;
    },
    async pickFiles() {
      await wait(200);
      return [`${U}\\Downloads\\ER0000.sl2`];
    },
    async pickFolder() {
      return 'G:\\Games\\Signal Drift\\userdata';
    },
    async pickArchive() {
      return `${U}\\Downloads\\hollow-knight-20261118.checkpoint`;
    },
    async pickSaveLocation(name) {
      if (name.includes('\\')) return name;
      return `${U}\\Desktop\\${name}`;
    },
    async checkUpdate() {
      await wait(900);
      mockUpdate = MOCK_UPDATE;
      updateSubs.forEach((cb) => cb(MOCK_UPDATE));
      return MOCK_UPDATE;
    },
    async pendingUpdate() {
      return mockUpdate;
    },
    async openReleasesPage() {},
    async storageReport() {
      await wait(200);
      const byGame = new Map<string, { gameKey: string; title: string; versions: number; bytes: number }>();
      for (const b of backups) {
        const g = byGame.get(b.gameKey) ?? { gameKey: b.gameKey, title: b.title, versions: 0, bytes: 0 };
        g.versions += 1;
        g.bytes += b.size;
        byGame.set(b.gameKey, g);
      }
      const list = [...byGame.values()].sort((a, b) => b.bytes - a.bytes);
      return { total: list.reduce((n, g) => n + g.bytes, 0), games: list };
    },
    async freeUpSpace() {
      await wait(900);
      // Keep the newest 3 unpinned versions of each game.
      const seen = new Map<string, number>();
      let freed = 0;
      backups = backups.filter((b) => {
        if (b.pinned) return true;
        const n = (seen.get(b.gameKey) ?? 0) + 1;
        seen.set(b.gameKey, n);
        if (n <= 3) return true;
        freed += b.size;
        return false;
      });
      libraryChanged();
      return freed;
    },
    async checkBackups() {
      for (let i = 0; i <= backups.length; i++) {
        emit({ op: 'check', done: i, total: backups.length, label: '' });
        await wait(60);
      }
      return { checked: backups.length, mended: 0, damaged: [] };
    },
    async moveBackups(dir) {
      for (let i = 0; i <= backups.length; i++) {
        emit({ op: 'move', done: i, total: backups.length, label: '' });
        await wait(60);
      }
      const oldDir = settings.vaultDir ?? `${U}\\Documents\\Checkpoint\\Vault`;
      settings = { ...settings, vaultDir: dir };
      libraryChanged();
      return { settings, copied: backups.length, failed: 0, oldDir };
    },
    async installUpdate() {
      const total = 9_400_000;
      for (let done = 0; done <= total; done += 940_000) {
        await wait(120);
        updateProgressSubs.forEach((cb) => cb({ done, total }));
      }
      await wait(400);
      throw new Error('This is the browser preview, so nothing was installed. In the app, Checkpoint restarts into the new version.');
    },
    onUpdateAvailable(cb) {
      updateSubs.add(cb);
      return () => updateSubs.delete(cb);
    },
    onUpdateProgress(cb) {
      updateProgressSubs.add(cb);
      return () => updateProgressSubs.delete(cb);
    },
    onProgress(cb) {
      progressSubs.add(cb);
      return () => progressSubs.delete(cb);
    },
    onLibraryUpdated(cb) {
      librarySubs.add(cb);
      return () => librarySubs.delete(cb);
    },
    onSessionSaved(cb) {
      sessionSubs.add(cb);
      return () => sessionSubs.delete(cb);
    },
    onSessionFailed() {
      return () => {};
    },
    onSavesSuggested() {
      return () => {};
    },
    onCloudReplaced() {
      return () => {};
    },
    onBatchStep(cb) {
      batchSubs.add(cb);
      return () => batchSubs.delete(cb);
    },
    onFileDrop() {
      return () => {};
    },
    window: { minimize() {}, toggleMaximize() {}, close() {}, setFullscreen() {} },
    overlay: {
      toggle() {
        overlayVisible = !overlayVisible;
        if (overlayVisible) overlayShown.forEach((cb) => cb(null));
        else overlayHidden.forEach((cb) => cb());
      },
      hide() {
        if (!overlayVisible) return;
        overlayVisible = false;
        overlayHidden.forEach((cb) => cb());
      },
      openMain() {
        overlayVisible = false;
        overlayHidden.forEach((cb) => cb());
      },
      onShown(cb) {
        overlayShown.add(cb);
        return () => overlayShown.delete(cb);
      },
      onHidden(cb) {
        overlayHidden.add(cb);
        return () => overlayHidden.delete(cb);
      },
      onOpenGame() {
        return () => {};
      },
      frameUrl() {
        return '';
      },
      async screenshot(gameKey) {
        const folder = gameKey ?? 'desktop';
        const now = new Date();
        const name = `${now.toISOString().slice(0, 19).replace('T', '_').replaceAll(':', '-')}.png`;
        const shot: Screenshot = { name, path: `${U}\\Pictures\\Checkpoint\\${folder}\\${name}`, taken: now.toISOString(), size: 2_400_000 };
        shots.set(folder, [shot, ...(shots.get(folder) ?? [])]);
        shotSubs.forEach((cb) => cb());
        return shot;
      },
    },
    async getPlaytime() {
      return structuredClone(playtime);
    },
    async secondPlaceStatus() {
      return second;
    },
    async setSecondPlace(picked) {
      settings = { ...settings, secondDir: picked && `${picked}\\Checkpoint backups` };
      second = settings.secondDir
        ? {
            dir: settings.secondDir,
            available: true,
            copying: false,
            waiting: 0,
            lastCopied: null,
            error: null,
            sameDrive: settings.secondDir.startsWith('C:'),
          }
        : null;
      copySecond();
      return settings;
    },
    async copyToSecondPlace() {
      copySecond();
    },
    onSecondPlace(cb) {
      secondSubs.add(cb);
      return () => secondSubs.delete(cb);
    },
    async openUninstaller() {
      window.open('?uninstall');
    },
    async setGamePause(key, pause) {
      const g = games.find((x) => x.key === key);
      if (g) g.pause = pause;
      libraryChanged();
    },
    setConsoleMode() {},
    async power() {},
    async controllerBattery() {
      return 2;
    },
    async setFavorite(key, favorite) {
      const g = games.find((x) => x.key === key);
      if (g) g.favorite = favorite;
      libraryChanged();
    },
    async listScreenshots(gameKey) {
      return [...(shots.get(gameKey ?? 'desktop') ?? [])];
    },
    async screenshotsFolder(gameKey) {
      return `${U}\\Pictures\\Checkpoint\\${gameKey ?? 'Desktop'}`;
    },
    screenshotUrl(_gameKey, name) {
      return shotSvg(name);
    },
    onScreenshotSaved(cb) {
      shotSubs.add(cb);
      return () => shotSubs.delete(cb);
    },
  };
  return api;
}
