import { useEffect, useRef, type ReactNode } from 'react';
import { createPortal } from 'react-dom';
import { AnimatePresence, motion } from 'motion/react';
import { X } from 'lucide-react';
import { dialogMotion, dur } from '../lib/motion';

interface Props {
  open: boolean;
  onClose(): void;
  title: string;
  /** Small label above the title, when the title alone does not say what the dialog does. */
  marker?: string;
  width?: number;
  children: ReactNode;
  footer?: ReactNode;
  /** Prevent closing (e.g. while a restore is running). */
  locked?: boolean;
}

export function Dialog({ open, onClose, title, marker, width = 560, children, footer, locked }: Props) {
  const panel = useRef<HTMLDivElement>(null);
  const opener = useRef<Element | null>(null);
  // Keep the latest handlers in refs so the effect below runs only when the dialog opens or closes.
  // Re-running it on every render would hand focus back to the opener on each keystroke.
  const closeRef = useRef(onClose);
  const lockedRef = useRef(locked);
  closeRef.current = onClose;
  lockedRef.current = locked;

  useEffect(() => {
    if (!open) return;
    opener.current = document.activeElement;
    const t = window.setTimeout(() => {
      const root = panel.current;
      if (!root || root.contains(document.activeElement)) return;
      // Prefer an explicit target, then the first field, then the footer's last (primary) button.
      const target =
        root.querySelector<HTMLElement>('[data-autofocus]') ??
        root.querySelector<HTMLElement>('.dialog-body input, .dialog-body textarea, .dialog-body select') ??
        Array.from(root.querySelectorAll<HTMLElement>('.dialog-foot button:not([disabled])')).pop() ??
        root.querySelector<HTMLElement>('button:not([disabled])');
      target?.focus();
    }, 30);
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && !lockedRef.current) {
        e.stopPropagation();
        closeRef.current();
      }
      if (e.key === 'Tab' && panel.current) {
        const items = [...panel.current.querySelectorAll<HTMLElement>('button:not([disabled]), input:not([disabled]), select, textarea, [tabindex="0"], a[href]')];
        if (!items.length) return;
        const first = items[0];
        const last = items[items.length - 1];
        if (e.shiftKey && document.activeElement === first) {
          e.preventDefault();
          last.focus();
        } else if (!e.shiftKey && document.activeElement === last) {
          e.preventDefault();
          first.focus();
        }
      }
    };
    window.addEventListener('keydown', onKey, true);
    return () => {
      window.clearTimeout(t);
      window.removeEventListener('keydown', onKey, true);
      (opener.current as HTMLElement | null)?.focus?.();
    };
  }, [open]);

  // Portal to <body> so a dialog opened from inside a transformed (animated) panel
  // still covers the window.
  return createPortal(
    <AnimatePresence>
      {open && (
        <motion.div
          className="dialog-backdrop"
          initial={{ opacity: 0 }}
          animate={{ opacity: 1, transition: { duration: dur.med } }}
          exit={{ opacity: 0, transition: { duration: dur.fast } }}
          onMouseDown={(e) => e.target === e.currentTarget && !locked && onClose()}
        >
          <motion.div
            ref={panel}
            className="dialog"
            role="dialog"
            aria-modal="true"
            aria-labelledby="dialog-title"
            style={{ width }}
            {...dialogMotion}
          >
            <header className="dialog-head">
              <div>
                {marker && <div className="marker">{marker}</div>}
                <h2 id="dialog-title">{title}</h2>
              </div>
              {!locked && (
                <button className="btn btn-ghost btn-sm btn-icon" onClick={onClose} aria-label="Close" title="Close">
                  <X size={16} />
                </button>
              )}
            </header>
            <div className="dialog-body">{children}</div>
            {footer && <footer className="dialog-foot">{footer}</footer>}
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>,
    document.body,
  );
}
