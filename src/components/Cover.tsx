import { useState } from 'react';
import { useApp } from '../app/store';
import { monogram } from '../lib/format';
import type { GameView } from '../api';

interface Props {
  game: Pick<GameView, 'key' | 'title' | 'hasArt' | 'steamId'>;
  className?: string;
  eager?: boolean;
}

/** Game cover art with a monogram fallback when no artwork is available. */
export function Cover({ game, className = '', eager }: Props) {
  const { api } = useApp();
  const tryArt = game.hasArt || game.steamId !== null;
  // Track load state per game key so switching games never shows a stale state.
  const [loadedKey, setLoadedKey] = useState<string | null>(null);
  const [failedKey, setFailedKey] = useState<string | null>(null);
  const failed = !tryArt || failedKey === game.key;
  const loaded = loadedKey === game.key;

  return (
    <div className={`cover ${className}`}>
      {!failed && (
        <img
          key={game.key}
          ref={(img) => {
            // Cached images can finish before React attaches onLoad.
            if (img?.complete && img.naturalWidth > 0 && loadedKey !== game.key) setLoadedKey(game.key);
          }}
          src={api.artUrl(game.key)}
          alt=""
          draggable={false}
          loading={eager ? 'eager' : 'lazy'}
          decoding="async"
          className={loaded ? 'is-loaded' : ''}
          onLoad={() => setLoadedKey(game.key)}
          onError={() => setFailedKey(game.key)}
        />
      )}
      {(failed || !loaded) && (
        <div className={`cover-fallback${failed ? ' is-final' : ''}`} aria-hidden="true">
          <span className="cover-monogram">{monogram(game.title)}</span>
        </div>
      )}
    </div>
  );
}
