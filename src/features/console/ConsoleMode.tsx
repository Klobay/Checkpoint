import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { AnimatePresence, motion, useReducedMotion } from 'motion/react';
import type { Settings } from '../../api';
import { useApp } from '../../app/store';
import { ease } from '../../lib/motion';
import { showPointer } from '../../lib/pointer';
import { ConsoleShell } from './ConsoleShell';
import { feedback } from './consoleContext';

/**
 * Where console mode is in opening or closing. A black curtain hides the window going full
 * screen (Windows can't animate that), so the change looks like one smooth move:
 * covering → (full screen) → on → closing → (windowed) → off.
 */
type Phase = 'off' | 'covering' | 'on' | 'closing';

const wait = (ms: number) => new Promise((r) => window.setTimeout(r, ms));
/** Until the window has changed size (or 400 ms, if it doesn't), then a frame more for layout. */
const settle = () =>
  new Promise<void>((resolve) => {
    const done = () => {
      window.clearTimeout(t);
      window.removeEventListener('resize', done);
      window.setTimeout(resolve, 60);
    };
    const t = window.setTimeout(done, 400);
    window.addEventListener('resize', done);
  });

/** Console mode: the library full screen, for a controller. This part opens and closes it. */
export function ConsoleMode() {
  const { consoleMode, setConsoleMode, api } = useApp();
  const reduced = useReducedMotion() ?? false;
  const [phase, setPhase] = useState<Phase>('off');
  const [settings, setSettings] = useState<Settings | null>(null);
  const fx = useMemo(() => feedback(settings), [settings]);
  const fxRef = useRef(fx);
  fxRef.current = fx;
  const run = useRef(0);
  const phaseRef = useRef(phase);
  phaseRef.current = phase;

  useEffect(() => {
    if (consoleMode) api.getSettings().then(setSettings, () => {});
  }, [consoleMode, api]);

  // The game behind is paused from the first moment, and goes on as soon as this closes.
  useEffect(() => api.setConsoleMode(consoleMode), [consoleMode, api]);

  // Each change of mind starts a new sequence; an older one stops at its next step.
  useEffect(() => {
    const id = ++run.current;
    const alive = () => run.current === id;
    (async () => {
      if (consoleMode) {
        setPhase('covering');
        await wait(reduced ? 120 : 200);
        if (!alive()) return;
        api.window.setFullscreen(true);
        await settle();
        if (!alive()) return;
        setPhase('on');
        fxRef.current('open');
      } else if (phaseRef.current !== 'off') {
        fxRef.current('close');
        setPhase('closing');
        await wait(reduced ? 120 : 200);
        if (!alive()) return;
        api.window.setFullscreen(false);
        await settle();
        if (!alive()) return;
        setPhase('off');
      }
    })();
  }, [consoleMode, api, reduced]);

  // The desktop steps back while console mode is in front.
  useEffect(() => {
    document.documentElement.dataset.console = phase;
    if (phase === 'off') showPointer();
    return () => void delete document.documentElement.dataset.console;
  }, [phase]);

  const saves = useRef(0);
  const saveSettings = useCallback(
    (next: Settings) => {
      const mine = ++saves.current;
      setSettings(next);
      api.saveSettings(next).then(
        (saved) => mine === saves.current && setSettings(saved),
        () => fxRef.current('error'),
      );
    },
    [api],
  );

  return (
    <>
      <AnimatePresence>
        {phase === 'on' && <ConsoleShell key="console" fx={fx} settings={settings} saveSettings={saveSettings} exit={() => setConsoleMode(false)} />}
      </AnimatePresence>
      <AnimatePresence>
        {(phase === 'covering' || phase === 'closing') && (
          <motion.div
            key="curtain"
            className="console-curtain"
            aria-hidden="true"
            initial={{ opacity: 0 }}
            animate={{ opacity: 1, transition: { duration: reduced ? 0.1 : 0.18, ease } }}
            exit={{ opacity: 0, transition: { duration: reduced ? 0.1 : 0.22, ease } }}
          />
        )}
      </AnimatePresence>
    </>
  );
}
