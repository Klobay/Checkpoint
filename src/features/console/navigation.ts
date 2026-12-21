import type { GameView, PadCombo } from '../../api';

/** Which buttons the hints show. */
export type Pad = 'xbox' | 'playstation';
export type Family = Pad | 'keyboard';

export type ConsoleTab = 'recent' | 'favorites' | 'installed' | 'all' | 'stats';
export const TABS: { value: ConsoleTab; label: string }[] = [
  { value: 'recent', label: 'Recent' },
  { value: 'favorites', label: 'Favorites' },
  { value: 'installed', label: 'Installed' },
  { value: 'all', label: 'All games' },
  { value: 'stats', label: 'Stats' },
];

export type Action = 'left' | 'right' | 'up' | 'down' | 'a' | 'b' | 'x' | 'y' | 'lb' | 'rb' | 'menu';

/** PlayStation controllers by name or Sony's vendor ID; every other controller gets Xbox buttons. */
export function glyphFamily(id: string): Pad {
  return /054c|dualsense|dualshock|playstation/i.test(id) ? 'playstation' : 'xbox';
}

const time = (s: string | null | undefined) => (s ? Date.parse(s) : 0);
const lastUsed = (g: GameView) => Math.max(time(g.lastPlayed), time(g.lastModified));

/** The games a tab shows. Recent: played or saved at some point, newest first. */
export function tabGames(games: GameView[], tab: ConsoleTab): GameView[] {
  if (tab === 'installed') return games.filter((g) => g.installed);
  if (tab === 'favorites') return games.filter((g) => g.favorite);
  if (tab === 'stats') return [];
  if (tab === 'all') return games;
  return games.filter((g) => lastUsed(g) > 0).sort((a, b) => lastUsed(b) - lastUsed(a));
}

/** Move along a row without wrapping. */
export function nextIndex(i: number, delta: number, length: number): number {
  return Math.max(0, Math.min(length - 1, i + delta));
}

/** The tab left (−1) or right (1) of `tab`, wrapping around. */
export function nextTab(tab: ConsoleTab, delta: number): ConsoleTab {
  const i = TABS.findIndex((t) => t.value === tab);
  return TABS[(i + delta + TABS.length) % TABS.length].value;
}

const DEAD_ZONE = 0.5;
/** Standard gamepad layout: button index for each action. */
const BUTTONS: [number, Action][] = [
  [0, 'a'],
  [1, 'b'],
  [2, 'x'],
  [3, 'y'],
  [4, 'lb'],
  [5, 'rb'],
  [9, 'menu'],
  [12, 'up'],
  [13, 'down'],
  [14, 'left'],
  [15, 'right'],
];

const COMBO_BUTTONS: Record<PadCombo, number[]> = {
  'view+menu': [8, 9],
  'view+lb': [8, 4],
  'view+rb': [8, 5],
  'lb+rb': [4, 5],
  off: [],
};

export function comboActions(combo: PadCombo = 'view+menu'): Set<Action> {
  const parts = COMBO_BUTTONS[combo] ?? [];
  return new Set(BUTTONS.filter(([i]) => parts.includes(i)).map(([, a]) => a));
}

/** The buttons held together that open the overlay, so none of them acts on its own. */
export function overlayCombo(buttons: boolean[], combo: PadCombo = 'view+menu'): boolean {
  const need = COMBO_BUTTONS[combo] ?? [];
  return need.length > 0 && need.every((i) => !!buttons[i]);
}

/** What a controller is pressing now: buttons, D-pad and the left stick. */
export function padActions(buttons: boolean[], axes: number[], combo: PadCombo = 'view+menu'): Set<Action> {
  if (overlayCombo(buttons, combo)) return new Set();
  const out = new Set<Action>(BUTTONS.filter(([i]) => buttons[i]).map(([, a]) => a));
  const [x = 0, y = 0] = axes;
  if (Math.abs(x) >= DEAD_ZONE && Math.abs(x) >= Math.abs(y)) out.add(x > 0 ? 'right' : 'left');
  else if (Math.abs(y) >= DEAD_ZONE) out.add(y > 0 ? 'down' : 'up');
  return out;
}

const KEYS: Record<string, Action> = {
  arrowleft: 'left',
  arrowright: 'right',
  arrowup: 'up',
  arrowdown: 'down',
  enter: 'a',
  ' ': 'a',
  escape: 'b',
  backspace: 'b',
  q: 'lb',
  e: 'rb',
  p: 'x',
  s: 'y',
  m: 'menu',
};

export function keyAction(key: string): Action | null {
  return KEYS[key.toLowerCase()] ?? null;
}

/** A held direction repeats after this pause, then this often (ms). */
export const REPEAT = { delay: 380, every: 110 };

/** Whether a direction held since `pressedAt` and last acted on at `lastAt` acts again at `now`. */
export function repeatDue(pressedAt: number, lastAt: number, now: number): boolean {
  if (now - pressedAt < REPEAT.delay) return false;
  return lastAt === pressedAt || now - lastAt >= REPEAT.every;
}

/** How many games the top row of Home holds. */
export const ROW_SIZE = 10;

/** The top row: the games used most recently (played, or saves changed), then the rest. */
export function rowGames(list: GameView[], size = ROW_SIZE): GameView[] {
  return [...list].sort((a, b) => lastUsed(b) - lastUsed(a)).slice(0, size);
}

/** Below the row: every game of the tab, A to Z. */
export function gridGames(list: GameView[]): GameView[] {
  return [...list].sort((a, b) => a.title.localeCompare(b.title, undefined, { sensitivity: 'base' }));
}

/**
 * Where a direction goes from game `i` of a grid `cols` wide holding `length` games: the
 * same place at a side, the last game when the row below is shorter, `'out'` above the top.
 */
export function gridMove(i: number, a: 'left' | 'right' | 'up' | 'down', cols: number, length: number): number | 'out' {
  if (a === 'up') return i < cols ? 'out' : i - cols;
  if (length === 0) return 0;
  if (a === 'left') return i % cols === 0 ? i : i - 1;
  if (a === 'right') return i % cols === cols - 1 || i === length - 1 ? i : i + 1;
  if (i + cols < length) return i + cols;
  const lastRow = Math.floor((length - 1) / cols);
  return Math.floor(i / cols) < lastRow ? length - 1 : i;
}
