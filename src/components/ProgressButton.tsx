import { useCallback, useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import { AnimatePresence, motion } from 'motion/react';
import { dur, ease } from '../lib/motion';

export type ProgressPhase = 'idle' | 'running' | 'success' | 'error';

interface Props {
  phase: ProgressPhase;
  /** 0..1 while running; null for "working, amount unknown". */
  progress?: number | null;
  icon?: ReactNode;
  children: ReactNode;
  onClick(): void;
  disabled?: boolean;
  /** Read out while running, e.g. "Backing up 2 of 5". */
  runningLabel: string;
  doneLabel?: string;
  /** Secondary: a dark button at rest (when another action on the page is the main one). */
  variant?: 'primary' | 'secondary';
}

const ORANGE = '#ff6a00';
const TRACK = '#2a2a2a';
const ELEVATED = '#1c1c1c';
const DANGER = '#e15d55';
const H = 36;

/**
 * A primary button that becomes its own progress bar, fills, then folds into a
 * circle and draws a checkmark (or a cross when it failed).
 */
export function ProgressButton({ phase, progress = null, icon, children, onClick, disabled, runningLabel, doneLabel = 'Done', variant = 'primary' }: Props) {
  // The button's width as a button, measured from an invisible copy of its label.
  const sizer = useRef<HTMLSpanElement>(null);
  const [w, setW] = useState(0);

  useLayoutEffect(() => {
    const el = sizer.current;
    if (!el) return;
    const measure = () => setW(el.offsetWidth);
    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  const shape =
    phase === 'idle'
      ? { width: w, height: H, borderRadius: 8, backgroundColor: variant === 'primary' ? ORANGE : ELEVATED }
      : phase === 'running'
        ? { width: w, height: 8, borderRadius: 4, backgroundColor: TRACK }
        : { width: H, height: H, borderRadius: H / 2, backgroundColor: phase === 'error' ? DANGER : ORANGE };

  return (
    // Keeps the button's footprint while it morphs, so nothing around it moves.
    <span className="pbtn-wrap" style={{ width: w || undefined, height: H }}>
      <span ref={sizer} className={`btn btn-${variant} btn-md pbtn-sizer`} aria-hidden="true">
        {icon}
        <span>{children}</span>
      </span>
      <motion.button
        type="button"
        className={`btn btn-${variant} pbtn is-${phase}`}
        onClick={phase === 'idle' ? onClick : undefined}
        disabled={disabled && phase === 'idle'}
        aria-disabled={phase !== 'idle' || undefined}
        aria-busy={phase === 'running' || undefined}
        initial={false}
        animate={shape}
        transition={{ duration: dur.slow, ease }}
      >
        <AnimatePresence initial={false} mode="popLayout">
          {phase === 'idle' && (
            <motion.span
              key="label"
              className="pbtn-label"
              initial={{ opacity: 0 }}
              animate={{ opacity: 1, transition: { duration: dur.med, delay: dur.slow * 0.8 } }}
              exit={{ opacity: 0, transition: { duration: dur.fast } }}
            >
              {icon}
              <span>{children}</span>
            </motion.span>
          )}
          {phase === 'running' && (
            <motion.span
              key="fill"
              className={`pbtn-fill${progress === null ? ' is-unknown' : ''}`}
              initial={{ scaleX: 0 }}
              animate={{ scaleX: progress ?? 1 }}
              exit={{ opacity: 0 }}
              transition={{ duration: dur.slow, ease }}
            />
          )}
          {(phase === 'success' || phase === 'error') && (
            <motion.svg
              key="mark"
              className="pbtn-mark"
              viewBox="0 0 24 24"
              width={18}
              height={18}
              initial={{ opacity: 0 }}
              animate={{ opacity: 1 }}
              exit={{ opacity: 0 }}
              aria-hidden="true"
            >
              {phase === 'success' ? (
                <motion.path
                  d="M5 12.5l4.5 4.5L19 7.5"
                  initial={{ pathLength: 0 }}
                  animate={{ pathLength: 1 }}
                  transition={{ duration: dur.slow, ease, delay: dur.slow * 0.8 }}
                />
              ) : (
                <>
                  <motion.path
                    d="M7 7l10 10"
                    initial={{ pathLength: 0 }}
                    animate={{ pathLength: 1 }}
                    transition={{ duration: dur.med, ease, delay: dur.slow * 0.8 }}
                  />
                  <motion.path
                    d="M17 7L7 17"
                    initial={{ pathLength: 0 }}
                    animate={{ pathLength: 1 }}
                    transition={{ duration: dur.med, ease, delay: dur.slow * 0.8 + dur.med }}
                  />
                </>
              )}
            </motion.svg>
          )}
        </AnimatePresence>
      </motion.button>
      <span className="sr-only" aria-live="polite">
        {phase === 'running' ? runningLabel : phase === 'success' ? doneLabel : phase === 'error' ? 'Finished with problems' : ''}
      </span>
    </span>
  );
}

/** Shows a finished mark for a moment, then lets the button turn back into a button. */
export function useDoneFlash(ms = 1300) {
  const [flash, setFlash] = useState<'success' | 'error' | null>(null);
  const timer = useRef<number | undefined>(undefined);
  useEffect(() => () => window.clearTimeout(timer.current), []);
  const show = useCallback(
    (r: 'success' | 'error') => {
      setFlash(r);
      window.clearTimeout(timer.current);
      timer.current = window.setTimeout(() => setFlash(null), ms);
    },
    [ms],
  );
  return [flash, show] as const;
}
