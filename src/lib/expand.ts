import type { Route } from '../app/store';

export type Box = { left: number; top: number; width: number; height: number };

/** The card a game's page grows out of: where it was on screen when clicked. */
export interface ExpandOrigin {
  key: string;
  card: Box;
  screen: Box;
}

let origin: ExpandOrigin | null = null;
export const setExpandOrigin = (o: ExpandOrigin | null) => {
  origin = o;
};
export const getExpandOrigin = () => origin;

/** `clip-path` that shows only the card's area of the screen. */
export function clipInset(card: Box, screen: Box, radius = 12): string {
  const t = Math.round(card.top - screen.top);
  const r = Math.round(screen.left + screen.width - (card.left + card.width));
  const b = Math.round(screen.top + screen.height - (card.top + card.height));
  const l = Math.round(card.left - screen.left);
  return `inset(${t}px ${r}px ${b}px ${l}px round ${radius}px)`;
}

/** Transform (origin top left) that lays an element at `to` over the box `from`. */
export function flip(from: Box, to: Box) {
  return { x: from.left - to.left, y: from.top - to.top, scaleX: from.width / to.width, scaleY: from.height / to.height };
}

/** Screen order: Library, then Settings and the screens opened from it. A game's page counts as the Library. */
const ORDER: Route[] = ['library', 'stats', 'settings', 'backup', 'import', 'activity'];
const place = (r: Route | null) => ORDER.indexOf(r === 'game' ? 'library' : (r ?? 'library'));

export type ScreenTransition = { kind: 'slide' | 'fade' | 'expand' | 'collapse'; dir: number; clip: string | null };

/** How the screen changes: slide by sidebar direction, or grow/shrink a game's page from its card. */
export function screenTransition(route: Route, prev: Route | null, selectedKey: string | null, o: ExpandOrigin | null, reduced: boolean): ScreenTransition {
  const gameSwap = (route === 'game' && prev === 'library') || (route === 'library' && prev === 'game');
  if (gameSwap) {
    if (reduced || !o || o.key !== selectedKey) return { kind: 'fade', dir: 0, clip: null };
    return { kind: route === 'game' ? 'expand' : 'collapse', dir: 0, clip: clipInset(o.card, o.screen) };
  }
  const dir = Math.sign(place(route) - place(prev));
  return dir ? { kind: 'slide', dir, clip: null } : { kind: 'fade', dir: 0, clip: null };
}
