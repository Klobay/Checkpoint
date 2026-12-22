import { useEffect, useId, useLayoutEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import { AnimatePresence, motion } from 'motion/react';
import { Check, ChevronDown } from 'lucide-react';
import { menuMotion, menuOrigin, type MenuAnchor } from '../lib/menu';

interface Props<T extends string> {
  value: T;
  options: { value: T; label: string }[];
  onChange(v: T): void;
  /** Id of the visible label, read with the current value. */
  labelId?: string;
  disabled?: boolean;
}

/** A dropdown whose menu grows out of the button that opened it. */
export function Select<T extends string>({ value, options, onChange, labelId, disabled }: Props<T>) {
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(0);
  const [at, setAt] = useState<MenuAnchor & { width: number }>({ top: 0, left: 0, width: 0 });
  const [origin, setOrigin] = useState('50% 0');
  const trigger = useRef<HTMLButtonElement>(null);
  const list = useRef<HTMLUListElement>(null);
  const listId = useId();
  const current = options.find((o) => o.value === value);

  const place = () => {
    const r = trigger.current?.getBoundingClientRect();
    if (!r) return;
    const height = options.length * 36 + 10;
    // Open upward when there isn't room below.
    const below = window.innerHeight - r.bottom > height + 16;
    const anchor: MenuAnchor = below ? { top: r.bottom + 6, left: r.left } : { bottom: window.innerHeight - r.top + 6, left: r.left };
    setAt({ ...anchor, width: r.width });
    setOrigin(menuOrigin(r, anchor));
  };

  const show = () => {
    place();
    setActive(Math.max(0, options.findIndex((o) => o.value === value)));
    setOpen(true);
  };
  const close = (refocus = true) => {
    setOpen(false);
    if (refocus) trigger.current?.focus();
  };
  const pick = (i: number) => {
    onChange(options[i].value);
    close();
  };

  useLayoutEffect(() => {
    if (open) list.current?.focus();
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const onDown = (e: PointerEvent) => {
      const t = e.target as Node;
      if (!list.current?.contains(t) && !trigger.current?.contains(t)) close(false);
    };
    const onResize = () => close(false);
    window.addEventListener('pointerdown', onDown);
    window.addEventListener('resize', onResize);
    return () => {
      window.removeEventListener('pointerdown', onDown);
      window.removeEventListener('resize', onResize);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open]);

  const onListKey = (e: React.KeyboardEvent) => {
    const last = options.length - 1;
    const moves: Record<string, number> = { ArrowDown: Math.min(last, active + 1), ArrowUp: Math.max(0, active - 1), Home: 0, End: last };
    if (e.key in moves) {
      e.preventDefault();
      setActive(moves[e.key]);
    } else if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      pick(active);
    } else if (e.key === 'Escape') {
      // Handled here only: don't also leave the page.
      e.preventDefault();
      e.stopPropagation();
      close();
    } else if (e.key === 'Tab') {
      close(false);
    }
  };

  return (
    <>
      <button
        ref={trigger}
        type="button"
        disabled={disabled}
        className={`input select-trigger${open ? ' is-open' : ''}`}
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-controls={open ? listId : undefined}
        aria-labelledby={labelId ? `${labelId} ${listId}-value` : undefined}
        onClick={() => (open ? close() : show())}
        onKeyDown={(e) => {
          if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
            e.preventDefault();
            show();
          }
        }}
      >
        <span id={`${listId}-value`}>{current?.label}</span>
        <ChevronDown size={15} className="select-chevron" />
      </button>
      {createPortal(
        <AnimatePresence>
          {open && (
            <motion.ul
              ref={list}
              id={listId}
              role="listbox"
              tabIndex={-1}
              aria-labelledby={labelId}
              aria-activedescendant={`${listId}-${active}`}
              className="select-menu"
              style={{ top: at.top, bottom: at.bottom, left: at.left, minWidth: at.width, transformOrigin: origin }}
              onKeyDown={onListKey}
              {...menuMotion}
            >
              {options.map((o, i) => (
                <li
                  key={o.value}
                  id={`${listId}-${i}`}
                  role="option"
                  aria-selected={o.value === value}
                  className={`select-option${i === active ? ' is-active' : ''}`}
                  onPointerEnter={() => setActive(i)}
                  onClick={() => pick(i)}
                >
                  <span>{o.label}</span>
                  {o.value === value && <Check size={15} />}
                </li>
              ))}
            </motion.ul>
          )}
        </AnimatePresence>,
        document.body,
      )}
    </>
  );
}
