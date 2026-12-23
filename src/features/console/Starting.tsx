import { useEffect } from 'react';
import { motion } from 'motion/react';
import type { GameView } from '../../api';
import { Banner } from '../../components/Banner';
import { GameLogo } from '../../components/GameLogo';
import { dur, ease } from '../../lib/motion';
import { usePlay } from '../play/PlayButton';
import { Hints } from './Hints';
import { useConsole } from './consoleContext';
import { useButtons } from './useButtons';

/** After Play: the game's art until its window is there. It is gone once the game runs, or didn't come. */
export function Starting({ game, close }: { game: GameView; close(): void }) {
  const { fx } = useConsole();
  const { waiting } = usePlay(game);
  useEffect(() => {
    if (!waiting) close();
  }, [waiting, close]);
  const hide = () => {
    fx('back');
    close();
  };
  const nav = useButtons<HTMLDivElement>({ layer: 'starting', on: { b: hide } });
  return (
    <motion.div
      className="console-starting"
      role="status"
      initial={{ opacity: 0 }}
      animate={{ opacity: 1, transition: { duration: dur.slow, ease } }}
      exit={{ opacity: 0, transition: { duration: dur.slow, ease } }}
      {...nav}
    >
      <div className="console-bg" aria-hidden="true">
        <Banner game={game} />
      </div>
      <div className="console-starting-body">
        <GameLogo game={game} className="console-game-logo" />
        <h1 className="console-title">{game.title}</h1>
        <p className="console-meta">Starting with {game.activeSave}</p>
        <span className="console-loading" aria-hidden="true">
          <i />
        </span>
      </div>
      <Hints hints={[{ action: 'b', label: 'Hide', run: hide }]} />
    </motion.div>
  );
}
