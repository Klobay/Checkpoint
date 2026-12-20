import type { GameView } from '../../api';

/** Which buttons the hints show. */
export type Pad = 'xbox' | 'playstation';
export type Family = Pad | 'keyboard';

export type ConsoleTab = 'recent' | 'installed' | 'all';
export const TABS: { value: ConsoleTab; label: string }[] = [
  { value: 'recent', label: 'Recent' },
  { value: 'installed', label: 'Installed' },
  { value: 'all', label: 'All games' },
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

/** What a controller is pressing now: buttons, D-pad and the left stick. */
export function padActions(buttons: boolean[], axes: number[]): Set<Action> {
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
