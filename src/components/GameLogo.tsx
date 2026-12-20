import { useState } from 'react';
import { useApp } from '../app/store';
import type { GameView } from '../api';

/**
 * The game's logo (its name as artwork), shown over its banner. Nothing at all until it
 * has loaded, and nothing when the game has none: the game's name is always shown nearby.
 */
export function GameLogo({ game, className = '' }: { game: Pick<GameView, 'key' | 'title'>; className?: string }) {
  const { api, coverVersions } = useApp();
  const id = `${game.key}#${coverVersions[game.key] ?? 0}`;
  const [loadedKey, setLoadedKey] = useState<string | null>(null);
  const [failedKey, setFailedKey] = useState<string | null>(null);
  if (failedKey === id) return null;
  const loaded = loadedKey === id;
  return (
    <img
      key={id}
      ref={(img) => {
        if (img?.complete && img.naturalWidth > 0 && loadedKey !== id) setLoadedKey(id);
      }}
      className={`game-logo${loaded ? ' is-loaded' : ''} ${className}`.trim()}
      src={api.logoUrl(game.key, coverVersions[game.key])}
      alt={game.title}
      draggable={false}
      decoding="async"
      onLoad={() => setLoadedKey(id)}
      onError={() => setFailedKey(id)}
    />
  );
}
