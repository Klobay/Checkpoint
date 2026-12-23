import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import { AnimatePresence, motion } from 'motion/react';
import { menuAtPointer, menuMotion } from '../lib/menu';

export interface PopupItem {
  label: string;
  icon: React.ReactNode;
  run(): void;
  disabled?: boolean;
  /** Why it can't be used now, shown on hover. */
  title?: string;
}

const ITEM = 36;

/**
 * A small menu over everything, opened at a point (a right-click, or under the button that
 * opened it). Arrow keys move, Enter picks, Escape or a click elsewhere closes it.
 */
export function PopupMenu({
  at,
  items,
  label,
  width = 236,
  origin,
  anchor,
  onClose,
}: {
  at: { x: number; y: number } | null;
  items: PopupItem[];
  label: string;
  width?: number;
  /** Where it grows from (CSS transform-origin); the point it opened at by default. */
  origin?: string;
  /** The button that opened it: pressing it again is left to the button (to close the menu). */
  anchor?: React.RefObject<HTMLElement | null>;
  onClose(): void;
}) {
  const list = useRef<HTMLUListElement>(null);
  const usable = items.map((it, i) => (it.disabled ? -1 : i)).filter((i) => i >= 0);
  const [active, setActive] = useState(usable[0] ?? 0);
  const place = at ? menuAtPointer(at.x, at.y, width, items.length * ITEM + 10, window.innerWidth, window.innerHeight) : null;

  useLayoutEffect(() => {
    if (!at) return;
    setActive(usable[0] ?? 0);
    list.current?.focus();
    // Only when it opens.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [at]);

  useEffect(() => {
    if (!at) return;
    const onDown = (e: PointerEvent) => {
      const t = e.target as Node;
      if (!list.current?.contains(t) && !anchor?.current?.contains(t)) onClose();
    };
    const onAway = () => onClose();
    window.addEventListener('pointerdown', onDown, true);
    window.addEventListener('resize', onAway);
    window.addEventListener('blur', onAway);
    document.addEventListener('scroll', onAway, true);
    return () => {
      window.removeEventListener('pointerdown', onDown, true);
      window.removeEventListener('resize', onAway);
      window.removeEventListener('blur', onAway);
      document.removeEventListener('scroll', onAway, true);
    };
  }, [at, onClose, anchor]);

  const pick = (i: number) => {
    const it = items[i];
    if (!it || it.disabled) return;
    onClose();
    it.run();
  };

  const onKey = (e: React.KeyboardEvent) => {
    const at = usable.indexOf(active);
    const last = usable.length - 1;
    const moves: Record<string, number | undefined> = {
      ArrowDown: usable[at >= last ? 0 : at + 1],
      ArrowUp: usable[at <= 0 ? last : at - 1],
      Home: usable[0],
      End: usable[last],
    };
    if (e.key in moves) {
      e.preventDefault();
      if (moves[e.key] !== undefined) setActive(moves[e.key]!);
    } else if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      pick(active);
    } else if (e.key === 'Escape' || e.key === 'Tab') {
      // Handled here only: Escape shouldn't also leave the page.
      e.preventDefault();
      e.stopPropagation();
      onClose();
    }
  };

  return createPortal(
    <AnimatePresence>
      {at && place && (
        <motion.ul
          ref={list}
          role="menu"
          aria-label={label}
          tabIndex={-1}
          className="select-menu popup-menu"
          style={{ left: place.left, top: place.top, width, transformOrigin: origin ?? place.origin }}
          onKeyDown={onKey}
          onContextMenu={(e) => e.preventDefault()}
          {...menuMotion}
        >
          {items.map((it, i) => (
            <li
              key={it.label}
              role="menuitem"
              aria-disabled={it.disabled || undefined}
              title={it.title}
              className={`select-option popup-menu-item${i === active ? ' is-active' : ''}`}
              // Moved, not entered: a menu that opens under a still mouse keeps its first item.
              onPointerMove={() => !it.disabled && i !== active && setActive(i)}
              onClick={() => pick(i)}
            >
              {it.icon}
              <span>{it.label}</span>
            </li>
          ))}
        </motion.ul>
      )}
    </AnimatePresence>,
    document.body,
  );
}
