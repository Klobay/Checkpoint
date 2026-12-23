import { memo } from 'react';
import type { GameView } from '../../api';
import { Cover } from '../../components/Cover';

interface Props {
  game: GameView;
  at: number;
  selected: boolean;
  small?: boolean;
  /** Load its cover now, also while it is off screen. */
  eager?: boolean;
  /** The mouse moved over it. */
  onPoint(at: number): void;
  onPress(at: number): void;
}

/** A game's cover on Home. Drawn again only when something about it changes: there can be hundreds. */
export const Tile = memo(function Tile({ game, at, selected, small, eager, onPoint, onPress }: Props) {
  return (
    <li role="option" aria-selected={selected} aria-label={game.title}>
      <button
        className={`console-tile${small ? ' is-small' : ''}${selected ? ' is-selected' : ''}`}
        tabIndex={-1}
        onPointerMove={(e) => !selected && (e.movementX || e.movementY) && onPoint(at)}
        onClick={() => onPress(at)}
      >
        <Cover game={game} eager={eager} />
        {game.running && <span className="console-tile-live">Playing</span>}
      </button>
    </li>
  );
});
