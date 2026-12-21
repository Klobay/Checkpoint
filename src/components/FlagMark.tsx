import { useEffect, useState } from 'react';
import { useReducedMotion } from 'motion/react';
import { LOGO_SIZE, POLE, rects, windFlag, WIND_FPS, WIND_FRAMES, type PixelRect } from '../lib/logo';

const STILL = rects(POLE);
const FRAMES = Array.from({ length: WIND_FRAMES }, (_, f) => rects(windFlag(f)));

export function useWind(still = false): number {
  const reduced = useReducedMotion() ?? false;
  const [frame, setFrame] = useState(0);
  useEffect(() => {
    if (reduced || still) return;
    const t = window.setInterval(() => setFrame((f) => (f + 1) % WIND_FRAMES), 1000 / WIND_FPS);
    return () => window.clearInterval(t);
  }, [reduced, still]);
  return frame;
}

export const Pixels = ({ list }: { list: PixelRect[] }) => (
  <>
    {list.map((r) => (
      <rect key={`${r.x},${r.y}`} x={r.x} y={r.y} width={r.w} height={r.h} fill={r.fill} />
    ))}
  </>
);

export const windFrame = (frame: number) => FRAMES[frame % FRAMES.length];

export function FlagMark({ size, className, still = false }: { size: number; className?: string; still?: boolean }) {
  const frame = useWind(still);
  return (
    <svg className={className} width={size} height={size} viewBox={`0 0 ${LOGO_SIZE} ${LOGO_SIZE}`} shapeRendering="crispEdges" aria-hidden="true" style={{ pointerEvents: 'none', flex: 'none' }}>
      <Pixels list={STILL} />
      <Pixels list={windFrame(frame)} />
    </svg>
  );
}
