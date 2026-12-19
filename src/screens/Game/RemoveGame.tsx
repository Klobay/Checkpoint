import { useEffect, useRef, useState } from 'react';
import { CLOSE_FIRST } from '../../features/play/play';
import { createPortal } from 'react-dom';
import { AnimatePresence, animate, motion, useMotionValue, useReducedMotion } from 'motion/react';
import { Trash2 } from 'lucide-react';
import type { GameView } from '../../api';
import { useApp } from '../../app/store';
import { dur, ease } from '../../lib/motion';
import { errorText } from '../../lib/errors';

/** How long the button has to be held before the window opens. */
export const HOLD_MS = 900;
const MORPH = { duration: 0.22, ease: [0.2, 0, 0, 1] as const };

/**
 * "Hold to remove": a long press fills the button, then the button itself grows into a
 * small window offering a plain or a permanent removal. Saves and backups stay.
 */
export function RemoveGame({ game, disabled = false }: { game: GameView; disabled?: boolean }) {
  const { api, refresh, toast } = useApp();
  const reduced = useReducedMotion() ?? false;
  const [open, setOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const fill = useMotionValue(0);
  const run = useRef<ReturnType<typeof animate> | null>(null);
  const layoutId = `remove-${game.key}`;

  const start = () => {
    if (open || busy) return;
    if (reduced) return setOpen(true);
    run.current?.stop();
    run.current = animate(fill, 1, {
      duration: (HOLD_MS / 1000) * (1 - fill.get()),
      ease: 'linear',
      onComplete: () => {
        setOpen(true);
        fill.set(0);
      },
    });
  };
  const cancel = () => {
    if (fill.get() >= 1 || open) return;
    run.current?.stop();
    run.current = animate(fill, 0, { duration: 0.15, ease });
  };

  const remove = async (permanent: boolean) => {
    setBusy(true);
    try {
      await api.removeGame(game.key, permanent);
      setOpen(false);
      toast({
        tone: 'success',
        title: `${game.title} removed`,
        detail: permanent ? 'It won’t be added again unless you add it yourself.' : 'Your saves and backups are still there.',
        action: {
          label: 'Undo',
          run: async () => {
            await api.restoreRemoved(game.key);
            refresh();
          },
        },
      });
      refresh();
    } catch (e) {
      toast({ tone: 'danger', title: 'Could not remove the game', detail: errorText(e) });
    } finally {
      setBusy(false);
    }
  };

  return (
    <>
      <span className="hold-slot">
        {!open && (
          <motion.button
            layoutId={layoutId}
            transition={MORPH}
            className="btn btn-ghost hold-btn"
            style={{ borderRadius: 10 }}
            animate={{ opacity: disabled ? 0.45 : 1 }}
            aria-label={`Hold to remove ${game.title}`}
            title={disabled ? CLOSE_FIRST : 'Hold to remove'}
            disabled={disabled}
            onPointerDown={(e) => {
              if (e.button === 0) start();
            }}
            onPointerUp={cancel}
            onPointerLeave={cancel}
            onPointerCancel={cancel}
            onKeyDown={(e) => {
              if ((e.key === 'Enter' || e.key === ' ') && !e.repeat) {
                e.preventDefault();
                start();
              }
            }}
            onKeyUp={(e) => {
              if (e.key === 'Enter' || e.key === ' ') cancel();
            }}
            onClick={(e) => e.preventDefault()}
          >
            <motion.span className="hold-fill" style={{ scaleX: fill }} aria-hidden="true" />
            <Trash2 size={16} />
            <span className="hold-label">Remove</span>
          </motion.button>
        )}
      </span>
      {createPortal(
        <AnimatePresence>
          {open && <RemoveWindow key="w" game={game} layoutId={layoutId} busy={busy} onClose={() => !busy && setOpen(false)} onRemove={remove} />}
        </AnimatePresence>,
        document.body,
      )}
    </>
  );
}

function RemoveWindow({
  game,
  layoutId,
  busy,
  onClose,
  onRemove,
}: {
  game: GameView;
  layoutId: string;
  busy: boolean;
  onClose(): void;
  onRemove(permanent: boolean): void;
}) {
  const panel = useRef<HTMLDivElement>(null);
  const close = useRef(onClose);
  close.current = onClose;

  useEffect(() => {
    const t = window.setTimeout(() => panel.current?.querySelector<HTMLElement>('[data-autofocus]')?.focus(), 230);
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.stopPropagation();
        e.preventDefault();
        close.current();
      }
      if (e.key === 'Tab' && panel.current) {
        const items = [...panel.current.querySelectorAll<HTMLElement>('button:not([disabled])')];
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
    };
  }, []);

  const content = {
    initial: { opacity: 0 },
    animate: { opacity: 1, transition: { duration: dur.fast, delay: 0.12 } },
    exit: { opacity: 0, transition: { duration: 0.08 } },
  };

  return (
    <motion.div
      className="remove-backdrop"
      initial={{ opacity: 0 }}
      animate={{ opacity: 1, transition: { duration: dur.med } }}
      exit={{ opacity: 0, transition: { duration: dur.med } }}
      onPointerDown={(e) => e.target === e.currentTarget && onClose()}
    >
      <motion.div
        ref={panel}
        layoutId={layoutId}
        transition={MORPH}
        className="remove-window"
        style={{ borderRadius: 16 }}
        role="dialog"
        aria-modal="true"
        aria-labelledby="remove-title"
      >
        <motion.div className="remove-content" {...content}>
          <h2 id="remove-title">Remove {game.title}?</h2>
          <p className="remove-lead">Your save files and backups stay where they are. This only changes what Checkpoint shows.</p>
          <div className="remove-options">
            <button className="remove-option" data-autofocus disabled={busy} onClick={() => onRemove(false)}>
              <strong>Remove</strong>
              <span>It comes back if the game is installed again or its saves change.</span>
            </button>
            <button className="remove-option is-danger" disabled={busy} onClick={() => onRemove(true)}>
              <strong>Remove permanently</strong>
              <span>Scans and save-database updates will never add it again. Add it by hand to bring it back.</span>
            </button>
          </div>
          <div className="remove-foot">
            <button className="btn btn-ghost btn-sm" onClick={onClose} disabled={busy}>
              Cancel
            </button>
          </div>
        </motion.div>
      </motion.div>
    </motion.div>
  );
}
