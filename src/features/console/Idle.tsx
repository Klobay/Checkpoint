import { useCallback, useEffect, useRef, useState } from 'react';
import { AnimatePresence, motion } from 'motion/react';
import { ease } from '../../lib/motion';

const AFTER_MS = 5 * 60_000;

/** Whether nothing was pressed for a while. `wake` notes a press; true when it only woke the screen. */
export function useIdle(enabled: boolean) {
  const [on, setOn] = useState(false);
  const last = useRef(Date.now());
  const dim = useRef(false);
  useEffect(() => {
    last.current = Date.now();
    if (!enabled) return;
    const t = window.setInterval(() => {
      if (dim.current || Date.now() - last.current < AFTER_MS) return;
      dim.current = true;
      setOn(true);
    }, 10_000);
    return () => {
      window.clearInterval(t);
      dim.current = false;
      setOn(false);
    };
  }, [enabled]);
  const wake = useCallback(() => {
    last.current = Date.now();
    if (!dim.current) return false;
    dim.current = false;
    setOn(false);
    return true;
  }, []);
  return { on, wake };
}

/** Darkens the screen; the clock moves a little every minute, so nothing burns in. */
export function Idle({ on }: { on: boolean }) {
  return (
    <AnimatePresence>
      {on && (
        <motion.div
          className="console-idle"
          aria-hidden="true"
          initial={{ opacity: 0 }}
          animate={{ opacity: 1, transition: { duration: 1.2, ease } }}
          exit={{ opacity: 0, transition: { duration: 0.2, ease } }}
        >
          <IdleClock />
        </motion.div>
      )}
    </AnimatePresence>
  );
}

function IdleClock() {
  const now = useNow();
  const m = Math.floor(now.getTime() / 60_000);
  return (
    <time style={{ left: `${10 + ((m * 37) % 60)}%`, top: `${15 + ((m * 23) % 60)}%` }}>
      {now.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}
    </time>
  );
}

/** The time, new each minute, on the minute. */
export function useNow() {
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    const t = window.setTimeout(() => setNow(new Date()), 60_000 - (Date.now() % 60_000) + 20);
    return () => window.clearTimeout(t);
  }, [now]);
  return now;
}
