import { useEffect, useRef, useState } from 'react';
import { hidePointer } from '../../lib/pointer';
import { moveFocus } from '../../lib/spatial';
import type { PadCombo } from '../../api';
import { comboActions, glyphFamily, keyAction, overlayCombo, padActions, repeatDue, type Action, type Family } from './navigation';
import { overlayOpen } from '../../lib/overlayState';

const DIRECTIONS: Action[] = ['left', 'right', 'up', 'down'];
export const dialogOpen = () => document.querySelector('.dialog-backdrop') !== null;

/** In a dialog (a confirmation, a program to pick), the controller moves focus and presses buttons. */
export function inDialog(a: Action) {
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
  if (a !== 'left' && a !== 'right' && a !== 'up' && a !== 'down') return;
  const items = [...panel.querySelectorAll<HTMLElement>('button:not([disabled]), [tabindex="0"]')].filter((el) => !el.closest('.dialog-head'));
  moveFocus(items, a);
}

/**
 * Controller and keyboard input for console mode. `onAction` gets each press (and
 * repeats of a held direction) with where it came from, for the button hints.
 */
const inFront = () => document.hasFocus() && !overlayOpen();

export function useConsoleInput(onAction: (a: Action, from: Family) => void, combo: PadCombo = 'view+menu', active: () => boolean = inFront) {
  const [family, setFamily] = useState<Family>('keyboard');
  const [connected, setConnected] = useState(false);
  const handler = useRef(onAction);
  handler.current = onAction;
  const comboRef = useRef(combo);
  comboRef.current = combo;
  const activeRef = useRef(active);
  activeRef.current = active;

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.defaultPrevented || e.ctrlKey || e.altKey || e.metaKey || dialogOpen() || !activeRef.current()) return;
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
    let combo = false;
    let frame = 0;
    const deferred = new Set<Action>();
    const suppressed = new Set<Action>();
    const poll = (now: number) => {
      frame = requestAnimationFrame(poll);
      const pad = [...(navigator.getGamepads?.() ?? [])].find((p) => p?.connected) ?? null;
      setConnected(pad !== null);
      if (!pad) {
        held.clear();
        deferred.clear();
        return;
      }
      const buttons = pad.buttons.map((b) => b.pressed);
      const pressed = padActions(buttons, [...pad.axes], 'off');
      if (!activeRef.current()) {
        held.clear();
        deferred.clear();
        pressed.forEach((a) => suppressed.add(a));
        return;
      }
      for (const a of [...suppressed]) if (!pressed.has(a)) suppressed.delete(a);
      if (overlayCombo(buttons, comboRef.current)) combo = true;
      else if (combo && !buttons.some(Boolean)) combo = false;
      if (combo) {
        held.clear();
        deferred.clear();
        return;
      }
      const from = glyphFamily(pad.id);
      const fire = (a: Action) => {
        setFamily(from);
        hidePointer();
        if (dialogOpen()) inDialog(a);
        else handler.current(a, from);
      };
      const wait = comboActions(comboRef.current);
      for (const a of [...held.keys()]) {
        if (pressed.has(a)) continue;
        held.delete(a);
        if (deferred.delete(a)) fire(a);
      }
      for (const a of pressed) {
        if (suppressed.has(a)) continue;
        const h = held.get(a);
        if (!h) {
          held.set(a, { at: now, last: now });
          if (wait.has(a)) deferred.add(a);
          else fire(a);
        } else if (DIRECTIONS.includes(a) && repeatDue(h.at, h.last, now)) {
          h.last = now;
          fire(a);
        }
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
