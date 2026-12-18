import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react';
import { AnimatePresence, motion, useReducedMotion } from 'motion/react';
import { ChevronLeft, ChevronRight } from 'lucide-react';
import type { GameView } from '../../api';
import { Cover } from '../../components/Cover';
import { StatusDot } from '../../components/StatusDot';
import { statusLine, statusTone } from '../../lib/format';
import { dur, ease } from '../../lib/motion';

interface Props {
  games: GameView[];
  selectedKey: string | null;
  onSelect(key: string): void;
  /** Enter on the selected tile. */
  onActivate(game: GameView): void;
}

const PAGE = 5;

export function Carousel({ games, selectedKey, onSelect, onActivate }: Props) {
  const track = useRef<HTMLDivElement>(null);
  const reduce = useReducedMotion();
  const [edges, setEdges] = useState({ start: true, end: false });
  const drag = useRef<{ x: number; left: number; moved: boolean; id: number } | null>(null);
  const suppressClick = useRef(false);
  const index = Math.max(0, games.findIndex((g) => g.key === selectedKey));

  const updateEdges = useCallback(() => {
    const t = track.current;
    if (!t) return;
    setEdges({ start: t.scrollLeft < 8, end: t.scrollLeft + t.clientWidth > t.scrollWidth - 8 });
  }, []);

  // Keep the selected tile centred.
  useLayoutEffect(() => {
    const t = track.current;
    const el = t?.querySelector<HTMLElement>(`[data-key="${CSS.escape(selectedKey ?? '')}"]`);
    if (!t || !el) return;
    const target = el.offsetLeft + el.offsetWidth / 2 - t.clientWidth / 2;
    t.scrollTo({ left: Math.max(0, target), behavior: reduce ? 'auto' : 'smooth' });
  }, [selectedKey, reduce, games.length]);

  // Vertical wheel scrolls horizontally (needs a non-passive listener).
  useEffect(() => {
    const t = track.current;
    if (!t) return;
    const onWheel = (e: WheelEvent) => {
      if (Math.abs(e.deltaY) <= Math.abs(e.deltaX)) return;
      e.preventDefault();
      t.scrollBy({ left: e.deltaY * 1.1, behavior: 'auto' });
    };
    t.addEventListener('wheel', onWheel, { passive: false });
    t.addEventListener('scroll', updateEdges, { passive: true });
    updateEdges();
    return () => {
      t.removeEventListener('wheel', onWheel);
      t.removeEventListener('scroll', updateEdges);
    };
  }, [updateEdges, games.length]);

  const move = (to: number) => {
    if (!games.length) return;
    const i = Math.max(0, Math.min(games.length - 1, to));
    onSelect(games[i].key);
  };

  const onKeyDown = (e: React.KeyboardEvent) => {
    const keys: Record<string, () => void> = {
      ArrowRight: () => move(index + 1),
      ArrowLeft: () => move(index - 1),
      Home: () => move(0),
      End: () => move(games.length - 1),
      PageDown: () => move(index + PAGE),
      PageUp: () => move(index - PAGE),
      Enter: () => games[index] && onActivate(games[index]),
    };
    const run = keys[e.key];
    if (run) {
      e.preventDefault();
      run();
    }
  };

  // Drag to scroll with the mouse (touch and pens scroll natively).
  const onPointerDown = (e: React.PointerEvent) => {
    if (e.pointerType !== 'mouse' || e.button !== 0 || !track.current) return;
    drag.current = { x: e.clientX, left: track.current.scrollLeft, moved: false, id: e.pointerId };
  };
  const onPointerMove = (e: React.PointerEvent) => {
    const d = drag.current;
    const t = track.current;
    if (!d || !t) return;
    const dx = e.clientX - d.x;
    if (!d.moved && Math.abs(dx) > 5) {
      d.moved = true;
      t.setPointerCapture(d.id);
      t.classList.add('is-dragging');
    }
    if (d.moved) t.scrollLeft = d.left - dx;
  };
  const endDrag = () => {
    const d = drag.current;
    drag.current = null;
    if (d?.moved) {
      suppressClick.current = true;
      track.current?.classList.remove('is-dragging');
      // Select the tile nearest the centre once the drag ends.
      const t = track.current!;
      const mid = t.scrollLeft + t.clientWidth / 2;
      let best: { key: string; dist: number } | null = null;
      t.querySelectorAll<HTMLElement>('[data-key]').forEach((el) => {
        const dist = Math.abs(el.offsetLeft + el.offsetWidth / 2 - mid);
        if (!best || dist < best.dist) best = { key: el.dataset.key!, dist };
      });
      if (best) onSelect((best as { key: string }).key);
    }
  };

  const page = (dir: 1 | -1) => move(index + dir * PAGE);

  return (
    <div className="carousel">
      <button className="carousel-nav carousel-prev" onClick={() => page(-1)} disabled={edges.start} aria-label="Previous games" tabIndex={-1}>
        <ChevronLeft size={20} />
      </button>
      <div
        ref={track}
        className={`carousel-track${edges.start ? '' : ' fade-start'}${edges.end ? '' : ' fade-end'}`}
        role="listbox"
        aria-label="Games"
        aria-orientation="horizontal"
        aria-activedescendant={selectedKey ? `tile-${games[index]?.key}` : undefined}
        tabIndex={0}
        onKeyDown={onKeyDown}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={endDrag}
        onPointerCancel={endDrag}
        onClickCapture={(e) => {
          if (suppressClick.current) {
            e.stopPropagation();
            suppressClick.current = false;
          }
        }}
      >
        <AnimatePresence initial={false} mode="popLayout">
          {games.map((g, i) => {
            const selected = g.key === selectedKey;
            const tone = statusTone(g.status);
            return (
              <motion.div
                key={g.key}
                id={`tile-${g.key}`}
                data-key={g.key}
                role="option"
                aria-selected={selected}
                aria-label={`${g.title}, ${statusLine(g)}`}
                className={`tile${selected ? ' is-selected' : ''}`}
                onClick={() => onSelect(g.key)}
                layout={reduce ? false : 'position'}
                initial={{ opacity: 0, scale: 0.96 }}
                animate={{ opacity: 1, scale: 1, transition: { duration: dur.slow, ease, delay: Math.min(i, 8) * 0.02 } }}
                exit={{ opacity: 0, scale: 0.96, transition: { duration: dur.fast, ease } }}
                transition={{ layout: { duration: dur.slow, ease } }}
              >
                <div className="tile-art">
                  <Cover game={g} eager={i < 8} />
                  {!g.installed && g.status !== 'noSaves' && <span className="tile-flag">Not installed</span>}
                </div>
                <div className="tile-title truncate">{g.title}</div>
                <div className={`tile-status tone-${tone}`}>
                  <StatusDot tone={tone} />
                  <span className="truncate">{statusLine(g)}</span>
                </div>
              </motion.div>
            );
          })}
        </AnimatePresence>
      </div>
      <button className="carousel-nav carousel-next" onClick={() => page(1)} disabled={edges.end} aria-label="More games" tabIndex={-1}>
        <ChevronRight size={20} />
      </button>
    </div>
  );
}
