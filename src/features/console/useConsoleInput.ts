import { useEffect, useRef, useState } from 'react';
import { hidePointer } from '../../lib/pointer';
import { moveFocus } from '../../lib/spatial';
import type { PadCombo } from '../../api';
import { comboActions, glyphFamily, isDirection, keyAction, overlayCombo, padActions, repeatDue, repeats, type Action, type Family } from './navigation';
import { overlayOpen } from '../../lib/overlayState';

const dialogOpen = () => document.querySelector('.dialog-backdrop') !== null;
const inFront = () => document.hasFocus() && !overlayOpen();

/** In a dialog (a confirmation, a program to pick), the controller moves focus and presses buttons. */
function inDialog(a: Action) {
  const panel = document.querySelector<HTMLElement>('.dialog-backdrop [role="dialog"]');
  if (!panel) return;
  if (a === 'b') {
    // From the dialog, like a real key press: it still reaches window listeners.
    panel.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
  } else if (a === 'a') (document.activeElement as HTMLElement | null)?.click();
  else if (isDirection(a)) {
    const items = [...panel.querySelectorAll<HTMLElement>('button:not([disabled]), [tabindex="0"]')].filter((el) => !el.closest('.dialog-head'));
    moveFocus(items, a);
  }
}

/** How often to look for a controller while there is none. */
const LOOK_MS = 250;

interface Options {
  /** The controller buttons that open the overlay together: none of them acts on its own. */
  combo?: PadCombo;
  /** Whether presses are for this window now. */
  active?: () => boolean;
  /** Sees every press first, also in dialogs; true keeps it from doing anything else. */
  intercept?: () => boolean;
  /** Set while text is typed: gets a real keyboard's characters, Backspace and Enter first. True: used. */
  typing?: React.RefObject<((key: string) => boolean) | null>;
}

/**
 * Controller and keyboard input for console mode and the overlay. `onAction` gets each press,
 * and repeats of a held direction, with where it came from for the button hints.
 */
export function useConsoleInput(onAction: (a: Action, from: Family, repeat: boolean) => void, options: Options = {}) {
  const [family, setFamily] = useState<Family>('keyboard');
  const [connected, setConnected] = useState(false);
  const latest = useRef({ onAction, ...options });
  latest.current = { onAction, ...options };

  useEffect(() => {
    const active = () => (latest.current.active ?? inFront)();

    const onKey = (e: KeyboardEvent) => {
      if (e.defaultPrevented || e.ctrlKey || e.altKey || e.metaKey || !active()) return;
      if (latest.current.intercept?.()) {
        e.preventDefault();
        e.stopPropagation();
        return;
      }
      if (dialogOpen()) return;
      const typed = e.key.length === 1 || e.key === 'Backspace' || e.key === 'Enter' ? (latest.current.typing?.current?.(e.key) ?? false) : false;
      const a = typed ? null : keyAction(e.key);
      if (!typed && !a) return;
      // Console mode covers the app: its own shortcuts (Esc goes back, ...) stay quiet.
      e.preventDefault();
      e.stopPropagation();
      setFamily('keyboard');
      if (a && (!e.repeat || repeats(a))) latest.current.onAction(a, 'keyboard', e.repeat);
    };
    window.addEventListener('keydown', onKey, true);

    // Held buttons and when each was pressed and last acted on.
    const held = new Map<Action, { at: number; last: number }>();
    /** Pressed, and part of the overlay's buttons: acts when let go, unless the others followed. */
    const deferred = new Set<Action>();
    /** Held since before this window was in front: do nothing until let go. */
    const suppressed = new Set<Action>();
    let combo = false;
    let stop = () => {};
    const forget = () => {
      held.clear();
      deferred.clear();
    };

    // Every frame with a controller, now and then without one.
    const next = (pad: boolean) => {
      if (pad) {
        const id = requestAnimationFrame(poll);
        stop = () => cancelAnimationFrame(id);
      } else {
        const id = window.setTimeout(() => poll(performance.now()), LOOK_MS);
        stop = () => window.clearTimeout(id);
      }
    };
    const poll = (now: number) => {
      const pad = [...(navigator.getGamepads?.() ?? [])].find((p) => p?.connected) ?? null;
      next(pad !== null);
      setConnected(pad !== null);
      if (!pad) return forget();
      const buttons = pad.buttons.map((b) => b.pressed);
      const pressed = padActions(buttons, [...pad.axes], 'off', new Set(held.keys()));
      if (!active()) {
        forget();
        pressed.forEach((a) => suppressed.add(a));
        return;
      }
      for (const a of [...suppressed]) if (!pressed.has(a)) suppressed.delete(a);
      const together = latest.current.combo ?? 'view+menu';
      if (overlayCombo(buttons, together)) combo = true;
      else if (combo && !buttons.some(Boolean)) combo = false;
      if (combo) return forget();

      const from = glyphFamily(pad.id);
      const fire = (a: Action, repeat = false) => {
        setFamily(from);
        hidePointer();
        if (latest.current.intercept?.()) return;
        if (dialogOpen()) inDialog(a);
        else latest.current.onAction(a, from, repeat);
      };
      const wait = comboActions(together);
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
        } else if (repeats(a) && repeatDue(h.at, h.last, now)) {
          h.last = now;
          fire(a, true);
        }
      }
    };
    poll(performance.now());
    return () => {
      window.removeEventListener('keydown', onKey, true);
      stop();
    };
  }, []);

  return { family, connected };
}
