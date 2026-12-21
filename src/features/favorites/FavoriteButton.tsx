import { Star } from 'lucide-react';
import type { GameView } from '../../api';
import { useFavorite } from './useFavorite';

export function FavoriteButton({ game }: { game: GameView }) {
  const fav = useFavorite(game);
  const label = fav.on ? `Remove ${game.title} from favorites` : `Add ${game.title} to favorites`;
  return (
    <button className={`btn btn-ghost btn-icon fav-btn${fav.on ? ' is-on' : ''}`} onClick={fav.toggle} aria-pressed={fav.on} aria-label={label} title={fav.on ? 'Favorite' : 'Add to favorites'}>
      <Star size={17} fill={fav.on ? 'currentColor' : 'none'} />
    </button>
  );
}
