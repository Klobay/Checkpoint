import { useEffect, useState } from 'react';
import { motion } from 'motion/react';

/** The flag's waving frames, in the logo's own coordinates. Shown at 2 frames a second, like an old game. */
const FLAG = [
  'M360 216 H776 V288 H712 V360 H776 V432 H712 V504 H776 V560 H360 Z',
  'M360 216 H496 V192 H640 V216 H776 V288 H712 V360 H776 V432 H712 V504 H776 V560 H640 V536 H496 V560 H360 Z',
  'M360 216 H496 V240 H640 V216 H776 V288 H712 V360 H776 V432 H712 V504 H776 V560 H640 V584 H496 V560 H360 Z',
];
const WAVE = [1, 0, 2, 0];
const FRAME_MS = 500;

// Timeline, in seconds.
const POLE = { delay: 0.15, duration: 0.45 };
const HOIST = { delay: 0.45, duration: 0.5 };
const ZOOM_AT = 1.9;
const ZOOM = 0.7;
/** Share of the zoom after which the flag fills the window and starts to dissolve. */
const FILLED = 0.65;

const rise = [0.2, 0.8, 0.2, 1] as const;
const plunge = [0.45, 0, 0.9, 0.35] as const;

/** How long the zoom takes, so the app can time its own entrance to it. */
export const SPLASH_ZOOM = { duration: ZOOM, filled: FILLED };

/**
 * The opening: the pole draws up, the flag is hoisted and waves, then the
 * camera flies into the flag and the library shows through. A click or key
 * skips straight to the zoom.
 */
export function Splash({ onReveal, onDone }: { onReveal(): void; onDone(): void }) {
  const [frame, setFrame] = useState(0);
  const [zooming, setZooming] = useState(false);

  useEffect(() => {
    const wave = window.setInterval(() => setFrame((f) => f + 1), FRAME_MS);
    const zoom = window.setTimeout(() => setZooming(true), ZOOM_AT * 1000);
    return () => {
      window.clearInterval(wave);
      window.clearTimeout(zoom);
    };
  }, []);

  useEffect(() => {
    if (zooming) {
      onReveal();
      return;
    }
    const skip = () => setZooming(true);
    window.addEventListener('pointerdown', skip);
    window.addEventListener('keydown', skip);
    return () => {
      window.removeEventListener('pointerdown', skip);
      window.removeEventListener('keydown', skip);
    };
  }, [zooming, onReveal]);

  return (
    <motion.div
      className="splash"
      aria-hidden="true"
      initial={{ backgroundColor: 'rgba(9, 9, 9, 1)' }}
      animate={zooming ? { backgroundColor: 'rgba(9, 9, 9, 0)', transition: { delay: ZOOM * FILLED, duration: ZOOM * (1 - FILLED) } } : {}}
    >
      <motion.svg
        className="splash-mark"
        viewBox="192 200 624 624"
        // Fly toward the middle of the flag.
        style={{ originX: 0.5, originY: 0.3 }}
        animate={
          zooming ? { scale: 40, opacity: [1, 1, 0], transition: { duration: ZOOM, ease: plunge, opacity: { duration: ZOOM, times: [0, FILLED, 1] } } } : {}
        }
        onAnimationComplete={() => zooming && onDone()}
      >
        <motion.rect
          x="232"
          y="784"
          width="304"
          height="40"
          rx="20"
          fill="#383838"
          initial={{ opacity: 0 }}
          animate={{ opacity: 1, transition: { duration: 0.2 } }}
        />
        <motion.rect
          x="304"
          y="200"
          width="56"
          height="600"
          rx="28"
          fill="#F5F5F5"
          style={{ originY: 1 }}
          initial={{ scaleY: 0 }}
          animate={{ scaleY: 1, transition: { ...POLE, ease: rise } }}
        />
        <motion.path
          d={FLAG[WAVE[frame % WAVE.length]]}
          fill="#FF6A00"
          initial={{ y: 240, opacity: 0 }}
          animate={{ y: 0, opacity: 1, transition: { ...HOIST, ease: rise, opacity: { delay: HOIST.delay, duration: 0.1 } } }}
        />
      </motion.svg>
    </motion.div>
  );
}
