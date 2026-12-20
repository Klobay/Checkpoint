import { useState } from 'react';
import { ImageIcon, Undo2 } from 'lucide-react';
import type { GameView } from '../../api';
import { useApp } from '../../app/store';
import { errorText } from '../../lib/errors';
import { PopupMenu } from '../../components/PopupMenu';

export type ImageKind = 'cover' | 'banner';
type Game = Pick<GameView, 'key' | 'title' | 'customCover' | 'customBanner'>;
type At = { kind: ImageKind; x: number; y: number };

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
  const banner = at?.kind === 'banner';
  const custom = banner ? game.customBanner : game.customCover;
  const word = banner ? 'banner' : 'cover';

  const done = async (work: () => Promise<unknown>, title: string) => {
    try {
      await work();
      bumpCover(game.key);
      toast({ tone: 'success', title, detail: game.title });
    } catch (e) {
      toast({ tone: 'danger', title: `Couldn't change the ${word}`, detail: errorText(e) });
    }
  };
  const change = async () => {
    const path = await api.pickImage();
    if (path) await done(() => api.setCover(game.key, path, banner), banner ? 'Banner changed' : 'Cover changed');
  };
  const reset = () => done(() => api.resetCover(game.key, banner), `Using the ${word} found online`);

  const items = [
    { label: `Change ${word}…`, icon: <ImageIcon size={15} />, run: change },
    ...(custom ? [{ label: `Use the ${word} found online`, icon: <Undo2 size={15} />, run: reset }] : []),
  ];
  return <PopupMenu at={at} items={items} label={`${game.title} ${word}`} onClose={onClose} />;
}
