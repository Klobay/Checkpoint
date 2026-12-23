import { useEffect, useRef, type ReactNode } from 'react';
import { AnimatePresence, animate, motion, useAnimate, useMotionValue, useReducedMotion, type AnimationPlaybackControls } from 'motion/react';
import { CheckCircle2, Info, X, XCircle } from 'lucide-react';
import { useApp, type Toast } from './store';
import { dur, ease } from '../lib/motion';

/** `hint`: the controller button that does what the newest toast offers, in console mode. */
export function Toasts({ hint }: { hint?: ReactNode }) {
  const { toasts } = useApp();
  const offer = hint ? [...toasts].reverse().find((t) => t.action) : undefined;
  return (
    <div className="toasts" aria-live="polite">
      <AnimatePresence initial={false}>
        {toasts.map((t) => (
          <ToastItem key={t.id} t={t} hint={t === offer ? hint : undefined} />
        ))}
      </AnimatePresence>
    </div>
  );
}

/** Swipe right to dismiss. The bar along the bottom shows how long it stays; hovering pauses it. */
function ToastItem({ t, hint }: { t: Toast; hint?: ReactNode }) {
  const { dismissToast } = useApp();
  const x = useMotionValue(0);
  const [bar, animateBar] = useAnimate();
  const timer = useRef<AnimationPlaybackControls | null>(null);
  const reduced = useReducedMotion();

  useEffect(() => {
    // With reduced motion the bar's animation ends at once, so time the toast by the clock.
    if (reduced) {
      const id = window.setTimeout(() => dismissToast(t.id), t.duration);
      return () => window.clearTimeout(id);
    }
    const c = animateBar(bar.current, { scaleX: [1, 0] }, { duration: t.duration / 1000, ease: 'linear' });
    timer.current = c;
    c.then(() => dismissToast(t.id));
    return () => c.stop();
    // Once per toast.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const pause = () => timer.current?.pause();
  const resume = () => timer.current?.play();

  return (
    <motion.div
      layout
      role="status"
      className={`toast toast-${t.tone ?? 'info'}`}
      style={{ x }}
      initial={{ opacity: 0, y: 8 }}
      animate={{ opacity: 1, y: 0, transition: { duration: dur.slow, ease } }}
      exit={{ opacity: 0, transition: { duration: dur.fast, ease } }}
      drag="x"
      // Only to the right, toward the window's edge; release decides where it goes.
      dragConstraints={{ left: 0 }}
      dragElastic={{ left: 0.08 }}
      dragMomentum={false}
      onPointerEnter={pause}
      onPointerLeave={resume}
      onDragStart={pause}
      onDragEnd={(_, info) => {
        if (info.offset.x > 80 || info.velocity.x > 500) {
          // Carry on off the edge, then go.
          animate(x, 420, { duration: dur.slow, ease }).then(() => dismissToast(t.id));
        } else {
          animate(x, 0, { duration: dur.med, ease });
          resume();
        }
      }}
    >
      {t.tone === 'success' ? <CheckCircle2 size={16} /> : t.tone === 'danger' ? <XCircle size={16} /> : <Info size={16} />}
      <div className="toast-text">
        <div className="toast-title">{t.title}</div>
        {t.detail && <div className="toast-detail">{t.detail}</div>}
        {t.action && (
          <button
            className="link-btn toast-action"
            onClick={() => {
              t.action!.run();
              dismissToast(t.id);
            }}
          >
            {hint}
            {t.action.label}
          </button>
        )}
      </div>
      <button className="toast-close" onClick={() => dismissToast(t.id)} aria-label="Dismiss">
        <X size={14} />
      </button>
      <span ref={bar} className="toast-timer" aria-hidden="true" />
    </motion.div>
  );
}
