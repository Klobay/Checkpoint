import { useState } from 'react';
import { useArt } from '../app/store';
import type { GameView } from '../api';
import { Cover } from './Cover';

/**
 * A game's wide background image, found like its cover. Until it loads, or when the
 * game has none, the cover shows instead, blurred into a soft light.
 */
export function Banner({ game }: { game: Pick<GameView, 'key' | 'title' | 'hasArt' | 'steamId'> }) {
  const { api, coverVersions } = useArt();
  const id = `${game.key}#${coverVersions[game.key] ?? 0}`;
  const [loadedKey, setLoadedKey] = useState<string | null>(null);
  const [failedKey, setFailedKey] = useState<string | null>(null);
  const loaded = loadedKey === id;
  return (
    <div className={`banner${loaded ? ' has-image' : ''}`}>
      {!loaded && <Cover game={game} eager />}
      {failedKey !== id && (
        <img
          key={id}
          ref={(img) => {
            if (img?.complete && img.naturalWidth > 0 && loadedKey !== id) setLoadedKey(id);
          }}
          className={`banner-image${loaded ? ' is-loaded' : ''}`}
          src={api.bannerUrl(game.key, coverVersions[game.key])}
          alt=""
          draggable={false}
          decoding="async"
          onLoad={() => setLoadedKey(id)}
          onError={() => setFailedKey(id)}
        />
      )}
    </div>
  );
}
