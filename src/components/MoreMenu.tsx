import { useCallback, useRef, useState } from 'react';
import { MoreHorizontal } from 'lucide-react';
import { PopupMenu, type PopupItem } from './PopupMenu';
import { Spinner } from './Spinner';

const WIDTH = 220;

interface Props {
  items: PopupItem[];
  /** What the menu is for, for screen readers: "More actions for Hades". */
  label: string;
  size?: 'sm' | 'md';
  busy?: boolean;
}

/** The "⋯" button at the end of a row of actions, with the ones used less. */
export function MoreMenu({ items, label, size = 'md', busy = false }: Props) {
  const [at, setAt] = useState<{ x: number; y: number } | null>(null);
  const button = useRef<HTMLButtonElement>(null);
  const close = useCallback(() => {
    setAt(null);
    button.current?.focus();
  }, []);
  if (items.length === 0) return null;
  const toggle = () => {
    if (at) return setAt(null);
    const r = button.current!.getBoundingClientRect();
    setAt({ x: Math.max(8, r.right - WIDTH), y: r.bottom + 6 });
  };
  return (
    <>
      <button
        ref={button}
        className={`btn btn-ghost btn-${size} btn-icon${at ? ' is-open' : ''}`}
        aria-label={busy ? `${label} (working)` : label}
        title="More"
        aria-haspopup="menu"
        aria-expanded={at !== null}
        onClick={toggle}
      >
        {busy ? <Spinner size={16} /> : <MoreHorizontal size={size === 'sm' ? 16 : 18} />}
      </button>
      <PopupMenu at={at} items={items} label={label} width={WIDTH} origin="right top" anchor={button} onClose={close} />
    </>
  );
}
