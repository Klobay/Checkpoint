import { dur, ease } from './motion';

type Rect = { left: number; top: number; right: number; bottom: number; width: number; height: number };
/** Where a fixed-position menu sits, as CSS `left`/`right`/`top`/`bottom` values. */
export type MenuAnchor = { left?: number; right?: number; top?: number; bottom?: number };

/**
 * `transform-origin` for a menu so it grows out of the control that opened it:
 * horizontally at the trigger's middle, vertically at the trigger's near edge.
 */
export function menuOrigin(trigger: Rect, at: MenuAnchor, viewportW = window.innerWidth, viewportH = window.innerHeight): string {
  const cx = trigger.left + trigger.width / 2;
  const x = at.left !== undefined ? `${Math.round(cx - at.left)}px` : `calc(100% - ${Math.round(viewportW - (at.right ?? 0) - cx)}px)`;
  let y: string;
  if (at.top !== undefined) y = `${Math.round(trigger.bottom - at.top)}px`;
  else {
    const menuBottom = viewportH - (at.bottom ?? 0);
    y = `calc(100% + ${Math.round(trigger.top - menuBottom)}px)`;
  }
  return `${x} ${y}`;
}

/** Scale and fade a menu in from its origin; out a little faster. */
export const menuMotion = {
  initial: { opacity: 0, scale: 0.94 },
  animate: { opacity: 1, scale: 1, transition: { duration: dur.slow, ease } },
  exit: { opacity: 0, scale: 0.96, transition: { duration: dur.fast, ease } },
};
