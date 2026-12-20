import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import { AnimatePresence, motion } from 'motion/react';
import { ImageIcon, Undo2 } from 'lucide-react';
import type { GameView } from '../../api';
import { useApp } from '../../app/store';
import { errorText } from '../../lib/errors';
import { menuAtPointer, menuMotion } from '../../lib/menu';

export type ImageKind = 'cover' | 'banner';
type Game = Pick<GameView, 'key' | 'title' | 'customCover' | 'customBanner'>;
type At = { kind: ImageKind; x: number; y: number };

const WIDTH = 236;
const ITEM = 36;

/**
 * Right-click (or the menu key) on a game's cover or banner to pick another image.
 * Spread `open('cover')` as a handler: `onContextMenu={open('cover')}`; render `menu` once.
 */
export function useImageMenu(game: Game) {
  const [at, setAt] = useState<At | null>(null);
  const open = (kind: ImageKind) => (e: React.MouseEvent) => {
    e.preventDefault();
    e.stopPropagation();
    let { clientX: x, clientY: y } = e;
    // From the keyboard there is no pointer: open over the element instead.
    if (x === 0 && y === 0) {
      const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
      x = r.left + r.width / 2;
      y = r.top + r.height / 2;
    }
    setAt({ kind, x, y });
  };
  return { open, menu: <ImageMenu game={game} at={at} onClose={() => setAt(null)} /> };
}

function ImageMenu({ game, at, onClose }: { game: Game; at: At | null; onClose(): void }) {
  const { api, bumpCover, toast } = useApp();
  const list = useRef<HTMLUListElement>(null);
  const [active, setActive] = useState(0);
  const custom = at?.kind === 'banner' ? game.customBanner : game.customCover;
  const word = at?.kind === 'banner' ? 'banner' : 'cover';
  const items = [
    { label: `Change ${word}…`, icon: <ImageIcon size={15} />, run: () => change() },
    ...(custom ? [{ label: `Use the ${word} found online`, icon: <Undo2 size={15} />, run: () => reset() }] : []),
  ];
  const place = at ? menuAtPointer(at.x, at.y, WIDTH, items.length * ITEM + 10, window.innerWidth, window.innerHeight) : null;

  const done = async (work: () => Promise<unknown>, title: string) => {
    try {
      await work();
      bumpCover(game.key);
      toast({ tone: 'success', title, detail: game.title });
    } catch (e) {
      toast({ tone: 'danger', title: `Couldn't change the ${word}`, detail: errorText(e) });
    }
  };
  const banner = at?.kind === 'banner';
  const change = async () => {
    onClose();
    const path = await api.pickImage();
    if (path) await done(() => api.setCover(game.key, path, banner), banner ? 'Banner changed' : 'Cover changed');
  };
  const reset = () => {
    onClose();
    done(() => api.resetCover(game.key, banner), `Using the ${word} found online`);
  };

  useLayoutEffect(() => {
    if (!at) return;
    setActive(0);
    list.current?.focus();
  }, [at]);

  useEffect(() => {
    if (!at) return;
    const onDown = (e: PointerEvent) => !list.current?.contains(e.target as Node) && onClose();
    const onAway = () => onClose();
    window.addEventListener('pointerdown', onDown, true);
    window.addEventListener('resize', onAway);
    window.addEventListener('blur', onAway);
    document.addEventListener('scroll', onAway, true);
    return () => {
      window.removeEventListener('pointerdown', onDown, true);
      window.removeEventListener('resize', onAway);
      window.removeEventListener('blur', onAway);
      document.removeEventListener('scroll', onAway, true);
    };
  }, [at, onClose]);

  const onKey = (e: React.KeyboardEvent) => {
    const last = items.length - 1;
    const moves: Record<string, number> = { ArrowDown: active === last ? 0 : active + 1, ArrowUp: active === 0 ? last : active - 1, Home: 0, End: last };
    if (e.key in moves) {
      e.preventDefault();
      setActive(moves[e.key]);
    } else if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      items[active]?.run();
    } else if (e.key === 'Escape' || e.key === 'Tab') {
      // Handled here only: Escape shouldn't also leave the page.
      e.preventDefault();
      e.stopPropagation();
      onClose();
    }
  };

  return createPortal(
    <AnimatePresence>
      {at && place && (
        <motion.ul
          ref={list}
          role="menu"
          aria-label={`${game.title} ${word}`}
          tabIndex={-1}
          className="select-menu image-menu"
          style={{ left: place.left, top: place.top, width: WIDTH, transformOrigin: place.origin }}
          onKeyDown={onKey}
          onContextMenu={(e) => e.preventDefault()}
          {...menuMotion}
        >
          {items.map((it, i) => (
            <li
              key={it.label}
              role="menuitem"
              className={`select-option image-menu-item${i === active ? ' is-active' : ''}`}
              onPointerEnter={() => setActive(i)}
              onClick={it.run}
            >
              {it.icon}
              <span>{it.label}</span>
            </li>
          ))}
        </motion.ul>
      )}
    </AnimatePresence>,
    document.body,
  );
}
