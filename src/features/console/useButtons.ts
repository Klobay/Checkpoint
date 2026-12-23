import { useEffect, useRef } from 'react';
import { useIsPresent, useReducedMotion } from 'motion/react';
import { moveFocus } from '../../lib/spatial';
import { useConsole, type Layer } from './consoleContext';
import { isDirection, type Action } from './navigation';

interface Options {
  /** False while something of its own lies on top. */
  active?: boolean;
  layer?: Layer;
  /** Remembers the focused button (by `data-id`) under this name. */
  name?: string;
  /** What the other buttons do. Without one, a button does nothing. */
  on?: Partial<Record<Action, () => void>>;
  /** Asked first; true when it used the press. */
  before?(a: Action): boolean;
}

/** Bring a button to the middle of the part that scrolls. */
function show(el: HTMLElement, smooth: boolean) {
  const scroller = el.closest<HTMLElement>('[data-scroll]');
  if (!scroller) return;
  const [r, s] = [el.getBoundingClientRect(), scroller.getBoundingClientRect()];
  scroller.scrollTo({ top: r.top - s.top + scroller.scrollTop - (s.height - r.height) / 2, behavior: smooth ? 'smooth' : 'auto' });
}

/**
 * A console screen made of buttons. The ones marked `data-nav` inside the returned element
 * take focus: directions move between them and A presses. Focus never gets lost: when the
 * focused button goes away, the one in its place takes over.
 */
export function useButtons<T extends HTMLElement = HTMLElement>({ active = true, layer = 'screen', name, on = {}, before }: Options) {
  const { handler, fx, layer: front, focused } = useConsole();
  const reduced = useReducedMotion() ?? false;
  const ref = useRef<T>(null);
  const last = useRef<{ el: HTMLElement; at: number } | null>(null);
  // Something on its way out no longer listens, even if it is drawn once more.
  const live = useIsPresent() && active && front === layer;

  const items = () => [...(ref.current?.querySelectorAll<HTMLElement>('[data-nav]') ?? [])];
  const go = (el: HTMLElement, smooth = !reduced) => {
    el.focus({ preventScroll: true });
    show(el, smooth);
  };
  const enter = () => {
    const all = items();
    const kept = name ? focused.get(name) : undefined;
    const el =
      (last.current && (all.includes(last.current.el) ? last.current.el : all[Math.min(last.current.at, all.length - 1)])) ||
      (kept && all.find((x) => x.dataset.id === kept)) ||
      all.find((x) => x.dataset.first !== undefined) ||
      all[0];
    if (el) go(el, false);
  };

  // After every change on screen: focus is on one of its buttons, unless a dialog has it.
  useEffect(() => {
    if (live && !ref.current?.contains(document.activeElement) && !document.querySelector('.dialog-backdrop')) enter();
  });

  if (live) {
    handler.current = (a) => {
      if (before?.(a)) return;
      const inside = ref.current?.contains(document.activeElement);
      if (isDirection(a)) {
        if (!inside) return enter();
        fx(moveFocus(items(), a, go) ? 'move' : 'edge');
      } else if (a === 'a') {
        if (inside) (document.activeElement as HTMLElement).click();
        else enter();
      } else on[a]?.();
    };
  }

  return {
    ref,
    onFocus: (e: React.FocusEvent) => {
      const el = (e.target as HTMLElement).closest<HTMLElement>('[data-nav]');
      if (!el) return;
      last.current = { el, at: items().indexOf(el) };
      if (name && el.dataset.id) focused.set(name, el.dataset.id);
    },
    // The mouse focuses what it moves over; a screen moving under a mouse at rest doesn't.
    onPointerMove: (e: React.PointerEvent) => {
      if (!live || (!e.movementX && !e.movementY)) return;
      const el = (e.target as HTMLElement).closest<HTMLElement>('[data-nav]');
      if (el && el !== document.activeElement) el.focus({ preventScroll: true });
    },
  };
}
