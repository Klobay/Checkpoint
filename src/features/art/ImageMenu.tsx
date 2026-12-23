import { useCallback, useState } from 'react';
import { ImageIcon, Undo2 } from 'lucide-react';
import type { GameView } from '../../api';
import { useApp } from '../../app/store';
import { errorText } from '../../lib/errors';
import { PopupMenu } from '../../components/PopupMenu';

export type ImageKind = 'cover' | 'banner';
type Game = Pick<GameView, 'key' | 'title' | 'customCover' | 'customBanner'>;

/**
 * Right-click (or the menu key) on a game's cover or banner to pick another image: use
 * `open(e, game, 'cover')` as the context menu handler, and render `menu` once, also for a whole grid.
 */
export function useImageMenu() {
  const [target, setTarget] = useState<{ game: Game; kind: ImageKind } | null>(null);
  const [at, setAt] = useState<{ x: number; y: number } | null>(null);
  const open = useCallback((e: React.MouseEvent, game: Game, kind: ImageKind) => {
    e.preventDefault();
    e.stopPropagation();
    let { clientX: x, clientY: y } = e;
    // From the keyboard there is no pointer: open over the element instead.
    if (x === 0 && y === 0) {
      const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
      x = r.left + r.width / 2;
      y = r.top + r.height / 2;
    }
    setTarget({ game, kind });
    setAt({ x, y });
  }, []);
  const close = useCallback(() => setAt(null), []);
  // It stays there once opened, so it can fade out with its words.
  return { open, menu: target && <ImageMenu {...target} at={at} onClose={close} /> };
}

interface MenuProps {
  game: Game;
  kind: ImageKind;
  at: { x: number; y: number } | null;
  onClose(): void;
}

function ImageMenu({ game, kind, at, onClose }: MenuProps) {
  const { api, bumpCover, toast } = useApp();
  const banner = kind === 'banner';
  const custom = banner ? game.customBanner : game.customCover;

  const done = async (work: () => Promise<unknown>, title: string) => {
    try {
      await work();
      bumpCover(game.key);
      toast({ tone: 'success', title, detail: game.title });
    } catch (e) {
      toast({ tone: 'danger', title: `Couldn't change the ${kind}`, detail: errorText(e) });
    }
  };
  const change = async () => {
    const path = await api.pickImage();
    if (path) await done(() => api.setCover(game.key, path, banner), banner ? 'Banner changed' : 'Cover changed');
  };
  const reset = () => done(() => api.resetCover(game.key, banner), `Using the ${kind} found online`);

  const items = [
    { label: `Change ${kind}…`, icon: <ImageIcon size={15} />, run: change },
    ...(custom ? [{ label: `Use the ${kind} found online`, icon: <Undo2 size={15} />, run: reset }] : []),
  ];
  return <PopupMenu at={at} items={items} label={`${game.title} ${kind}`} onClose={onClose} />;
}
