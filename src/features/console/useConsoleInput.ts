import { useEffect, useRef, useState } from 'react';
import { glyphFamily, keyAction, padActions, repeatDue, type Action, type Family } from './navigation';

const DIRECTIONS: Action[] = ['left', 'right', 'up', 'down'];
const dialogOpen = () => document.querySelector('.dialog-backdrop') !== null;

/** In a dialog (a confirmation, a program to pick), the controller moves focus and presses buttons. */
function inDialog(a: Action) {
  const panel = document.querySelector<HTMLElement>('.dialog-backdrop [role="dialog"]');
  if (!panel) return;
  if (a === 'b') {
    // From the dialog, like a real key press: it still reaches window listeners.
    panel.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
    return;
  }
  if (a === 'a') {
    (document.activeElement as HTMLElement | null)?.click();
    return;
  }
  const step = a === 'left' || a === 'up' ? -1 : a === 'right' || a === 'down' ? 1 : 0;
  if (!step) return;
  const items = [...panel.querySelectorAll<HTMLElement>('button:not([disabled]), [tabindex="0"]')];
  const i = items.indexOf(document.activeElement as HTMLElement);
  items[Math.max(0, Math.min(items.length - 1, i + step))]?.focus();
}

/**
 * Controller and keyboard input for console mode. `onAction` gets each press (and
 * repeats of a held direction) with where it came from, for the button hints.
 */
export function useConsoleInput(onAction: (a: Action, from: Family) => void) {
  const [family, setFamily] = useState<Family>('keyboard');
  const [connected, setConnected] = useState(false);
  const handler = useRef(onAction);
  handler.current = onAction;

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.defaultPrevented || e.ctrlKey || e.altKey || e.metaKey || dialogOpen()) return;
      const a = keyAction(e.key);
      if (!a) return;
      // Console mode covers the app: its own shortcuts (Esc goes back, ...) stay quiet.
      e.preventDefault();
      e.stopPropagation();
      setFamily('keyboard');
      handler.current(a, 'keyboard');
    };
    window.addEventListener('keydown', onKey, true);

    // Held buttons and when each was pressed and last acted on.
    const held = new Map<Action, { at: number; last: number }>();
    let frame = 0;
    const poll = (now: number) => {
      frame = requestAnimationFrame(poll);
      const pad = [...(navigator.getGamepads?.() ?? [])].find((p) => p?.connected) ?? null;
      setConnected(pad !== null);
      if (!pad) return held.clear();
      const pressed = padActions(
        pad.buttons.map((b) => b.pressed),
        [...pad.axes],
      );
      for (const a of [...held.keys()]) if (!pressed.has(a)) held.delete(a);
      for (const a of pressed) {
        const h = held.get(a);
        let fire = false;
        if (!h) {
          held.set(a, { at: now, last: now });
          fire = true;
        } else if (DIRECTIONS.includes(a) && repeatDue(h.at, h.last, now)) {
          h.last = now;
          fire = true;
        }
        if (!fire) continue;
        const from = glyphFamily(pad.id);
        setFamily(from);
        if (dialogOpen()) inDialog(a);
        else handler.current(a, from);
      }
    };
    frame = requestAnimationFrame(poll);
    return () => {
      window.removeEventListener('keydown', onKey, true);
      cancelAnimationFrame(frame);
    };
  }, []);

  return { family, connected };
}
