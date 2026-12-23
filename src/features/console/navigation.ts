import type { GameView, PadCombo } from '../../api';
import { lastUsed } from '../../lib/library';

/** Which buttons the hints show. */
export type Pad = 'xbox' | 'playstation';
export type Family = Pad | 'keyboard';

export type ConsoleTab = 'recent' | 'favorites' | 'installed' | 'stats';
export const TABS: { value: ConsoleTab; label: string }[] = [
  { value: 'recent', label: 'Recent' },
  { value: 'favorites', label: 'Favorites' },
  { value: 'installed', label: 'Installed' },
  { value: 'stats', label: 'Stats' },
];

export type Direction = 'left' | 'right' | 'up' | 'down';
export type Action = Direction | 'a' | 'b' | 'x' | 'y' | 'lb' | 'rb' | 'lt' | 'rt' | 'view' | 'menu' | 'pageup' | 'pagedown';

export const isDirection = (a: Action): a is Direction => a === 'left' || a === 'right' || a === 'up' || a === 'down';
/** What a held button does again and again; the rest act once per press. */
export const repeats = (a: Action) => isDirection(a) || a === 'pageup' || a === 'pagedown' || a === 'lt' || a === 'rt';

/** PlayStation controllers by name or Sony's vendor ID; every other controller gets Xbox buttons. */
export function glyphFamily(id: string): Pad {
  return /054c|dualsense|dualshock|playstation/i.test(id) ? 'playstation' : 'xbox';
}

/** The games a tab shows. Recent: played or saved at some point, newest first. */
export function tabGames(games: GameView[], tab: ConsoleTab): GameView[] {
  if (tab === 'installed') return games.filter((g) => g.installed);
  if (tab === 'favorites') return games.filter((g) => g.favorite);
  if (tab === 'stats') return [];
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

/** How far a stick is pushed to count, and how far it has to come back to stop counting. */
const PUSHED = 0.5;
const LET_GO = 0.35;
/** A held direction gives way only once the other axis is this much stronger. */
const TURNED = 1.4;
/** Standard gamepad layout: button index for each action. */
const BUTTONS: [number, Action][] = [
  [0, 'a'],
  [1, 'b'],
  [2, 'x'],
  [3, 'y'],
  [4, 'lb'],
  [5, 'rb'],
  [6, 'lt'],
  [7, 'rt'],
  [8, 'view'],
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

/** The direction a stick points in, or null. `held`: what it (or the D-pad) did a moment ago. */
function stick(x: number, y: number, held: Set<Action>): Direction | null {
  const was = held.has(x > 0 ? 'right' : 'left') ? 'x' : held.has(y > 0 ? 'down' : 'up') ? 'y' : null;
  const [ax, ay] = [Math.abs(x), Math.abs(y)];
  const across = was === 'x' ? ax >= LET_GO && ay < ax * TURNED : was === 'y' ? ax > ay * TURNED || ay < LET_GO : ax >= ay;
  if (across) return ax >= (was === 'x' ? LET_GO : PUSHED) ? (x > 0 ? 'right' : 'left') : null;
  return ay >= (was === 'y' ? LET_GO : PUSHED) ? (y > 0 ? 'down' : 'up') : null;
}

/** What a controller is pressing now: buttons, D-pad, the left stick, and the right one for pages. */
export function padActions(buttons: boolean[], axes: number[], combo: PadCombo = 'view+menu', held: Set<Action> = new Set()): Set<Action> {
  if (overlayCombo(buttons, combo)) return new Set();
  const out = new Set<Action>(BUTTONS.filter(([i]) => buttons[i]).map(([, a]) => a));
  const [x = 0, y = 0, , page = 0] = axes;
  const d = stick(x, y, held);
  if (d) out.add(d);
  const paged: Action = page > 0 ? 'pagedown' : 'pageup';
  if (Math.abs(page) >= (held.has(paged) ? LET_GO : PUSHED)) out.add(paged);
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
  '[': 'lt',
  ']': 'rt',
  '/': 'view',
  pageup: 'pageup',
  pagedown: 'pagedown',
};

export function keyAction(key: string): Action | null {
  return KEYS[key.toLowerCase()] ?? null;
}

/** A held direction repeats after this pause, then this often, and faster once held for long (ms). */
export const REPEAT = { delay: 380, every: 110, longAfter: 1400, fast: 60 };

/** Whether a direction held since `pressedAt` and last acted on at `lastAt` acts again at `now`. */
export function repeatDue(pressedAt: number, lastAt: number, now: number): boolean {
  if (now - pressedAt < REPEAT.delay) return false;
  return lastAt === pressedAt || now - lastAt >= (now - pressedAt >= REPEAT.longAfter ? REPEAT.fast : REPEAT.every);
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

/** Letters without their accents, in lower case. */
const plain = (s: string) => s.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();

/** The letter a title is filed under; '#' for digits and anything else. */
export function letterOf(title: string): string {
  const c = plain(title).charAt(0).toUpperCase();
  return c >= 'A' && c <= 'Z' ? c : '#';
}

/** From game `i` of a list sorted by name to the next letter (1), or back to where this one starts, then the one before (−1). */
export function letterJump(games: GameView[], i: number, delta: 1 | -1): number {
  const at = (n: number) => letterOf(games[n].title);
  if (!games.length) return 0;
  if (delta === 1) {
    const next = games.findIndex((_, n) => n > i && at(n) !== at(i));
    return next < 0 ? i : next;
  }
  const from = i > 0 && at(i - 1) !== at(i) ? i - 1 : i;
  return games.findIndex((_, n) => at(n) === at(from));
}

const words = (s: string) =>
  plain(s)
    .replace(/['’]/g, '')
    .split(/[^\p{L}\p{N}]+/u)
    .filter(Boolean);

/** Games with a word starting like each word typed; names that start with the search come first. */
export function searchGames(games: GameView[], query: string): GameView[] {
  const typed = words(query);
  if (!typed.length) return [];
  const start = typed.join(' ');
  const found = gridGames(games)
    .map((g) => ({ g, has: words(g.title) }))
    .filter(({ has }) => typed.every((t) => has.some((w) => w.startsWith(t))));
  const first = ({ has }: { has: string[] }) => (has.join(' ').startsWith(start) ? 0 : 1);
  return found.sort((a, b) => first(a) - first(b)).map(({ g }) => g);
}
