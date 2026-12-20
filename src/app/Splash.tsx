import { useEffect, useState } from 'react';
import { motion } from 'motion/react';
import { LOGO_SIZE, POLE, rects, waveFlag, type PixelRect } from '../lib/logo';

/** The flag's waving frames (fly half up, level, down, level). Shown at 2 frames a second, like an old game. */
const FRAMES = [-1, 0, 1, 0].map((dy) => rects(waveFlag(dy)));
const FRAME_MS = 500;
/** The base: the last two rows of the pole's pixels. */
const BASE_Y = LOGO_SIZE - 2;
const STAND = rects(POLE).filter((r) => r.y < BASE_Y);
const BASE = rects(POLE).filter((r) => r.y >= BASE_Y);

const Pixels = ({ list }: { list: PixelRect[] }) => (
  <>
    {list.map((r) => (
      <rect key={`${r.x},${r.y}`} x={r.x} y={r.y} width={r.w} height={r.h} fill={r.fill} />
    ))}
  </>
);

// Timeline, in seconds.
const POLE_RISE = { delay: 0.15, duration: 0.45 };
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
        viewBox={`0 0 ${LOGO_SIZE} ${LOGO_SIZE}`}
        shapeRendering="crispEdges"
        // Fly toward the middle of the flag.
        style={{ originX: 0.6, originY: 0.36 }}
        animate={
          zooming ? { scale: 40, opacity: [1, 1, 0], transition: { duration: ZOOM, ease: plunge, opacity: { duration: ZOOM, times: [0, FILLED, 1] } } } : {}
        }
        onAnimationComplete={() => zooming && onDone()}
      >
        <motion.g initial={{ opacity: 0 }} animate={{ opacity: 1, transition: { duration: 0.2 } }}>
          <Pixels list={BASE} />
        </motion.g>
        <motion.g style={{ originY: 1 }} initial={{ scaleY: 0 }} animate={{ scaleY: 1, transition: { ...POLE_RISE, ease: rise } }}>
          <Pixels list={STAND} />
        </motion.g>
        <motion.g
          initial={{ y: 10, opacity: 0 }}
          animate={{ y: 0, opacity: 1, transition: { ...HOIST, ease: rise, opacity: { delay: HOIST.delay, duration: 0.1 } } }}
        >
          <Pixels list={FRAMES[frame % FRAMES.length]} />
        </motion.g>
      </motion.svg>
    </motion.div>
  );
}
