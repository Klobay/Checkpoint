import type { ReactNode } from 'react';
import { motion } from 'motion/react';
import type { LucideIcon } from 'lucide-react';
import { dur, ease } from '../../lib/motion';
import type { Layer } from './consoleContext';
import { Hints } from './Hints';
import { useButtons } from './useButtons';

export interface SheetItem {
  label: string;
  icon?: LucideIcon;
  /** Below the label. */
  detail?: string;
  /** On the right: a count, or "On". */
  value?: string;
  danger?: boolean;
  /** Focused first, instead of the first item. */
  first?: boolean;
  run(): void;
}

interface Props {
  title?: string;
  /** A few words, or whatever the choice is about. */
  children?: ReactNode;
  items: SheetItem[];
  onClose(): void;
  layer?: Layer;
  /** While work runs: B and the empty space around it don't close it. */
  locked?: boolean;
}

/** A panel at the side with a list of things to do: the menu, a save, a backup. Another title makes it another list. */
export function Sheet(props: Props) {
  const { title, onClose, locked } = props;
  return (
    <motion.div
      className="console-sheet-backdrop"
      initial={{ opacity: 0 }}
      animate={{ opacity: 1, transition: { duration: dur.slow, ease } }}
      exit={{ opacity: 0, transition: { duration: dur.med, ease } }}
      onClick={(e) => e.target === e.currentTarget && !locked && onClose()}
    >
      <motion.div
        className="console-sheet"
        role="dialog"
        aria-label={title ?? 'Menu'}
        initial={{ x: 40 }}
        animate={{ x: 0, transition: { duration: dur.slow, ease } }}
        exit={{ x: 24, transition: { duration: dur.med, ease } }}
      >
        <SheetList key={title ?? ''} {...props} />
        <Hints hints={[{ action: 'a', label: 'Select' }, !locked && { action: 'b', label: 'Back', run: onClose }]} />
      </motion.div>
    </motion.div>
  );
}

function SheetList({ title, children, items, onClose, layer = 'screen', locked = false }: Props) {
  const close = () => !locked && onClose();
  const nav = useButtons<HTMLDivElement>({ layer, on: { b: close, menu: close } });
  return (
    <div className="console-sheet-scroll" data-scroll {...nav}>
      {title && <h2 className="console-sheet-title">{title}</h2>}
      {children && <div className="console-sheet-text">{children}</div>}
      {items.map((it) => (
        <button
          key={it.label}
          className={`console-item${it.danger ? ' is-danger' : ''}`}
          onClick={it.run}
          data-nav
          data-first={it.first || undefined}
          tabIndex={-1}
        >
          {it.icon && <it.icon aria-hidden="true" />}
          <span className="console-item-text">
            {it.label}
            {it.detail && <small>{it.detail}</small>}
          </span>
          {it.value && <span className="console-item-value">{it.value}</span>}
        </button>
      ))}
    </div>
  );
}
