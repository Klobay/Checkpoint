import { useState } from 'react';
import { useArt } from '../app/store';
import { monogram } from '../lib/format';
import type { GameView } from '../api';

interface Props {
  game: Pick<GameView, 'key' | 'title' | 'hasArt' | 'steamId'>;
  className?: string;
  eager?: boolean;
}

/** Game cover art with a monogram fallback when no artwork is available. */
export function Cover({ game, className = '', eager }: Props) {
  const { api, coverVersions } = useArt();
  const version = coverVersions[game.key] ?? 0;
  // Every game gets a try: the app looks covers up online by store ID or name.
  // Track load state per game and cover version so a change never shows a stale state.
  const id = `${game.key}#${version}`;
  const [loadedKey, setLoadedKey] = useState<string | null>(null);
  const [failedKey, setFailedKey] = useState<string | null>(null);
  const failed = failedKey === id;
  const loaded = loadedKey === id;

  return (
    <div className={`cover ${className}`}>
      {!failed && (
        <img
          key={id}
          ref={(img) => {
            // Cached images can finish before React attaches onLoad.
            if (img?.complete && img.naturalWidth > 0 && loadedKey !== id) setLoadedKey(id);
          }}
          src={api.artUrl(game.key, version)}
          alt=""
          draggable={false}
          loading={eager ? 'eager' : 'lazy'}
          decoding="async"
          className={loaded ? 'is-loaded' : ''}
          onLoad={() => setLoadedKey(id)}
          onError={() => setFailedKey(id)}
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
