import { useState } from 'react';
import { AnimatePresence, motion } from 'motion/react';
import { ChevronDown, FolderOpen } from 'lucide-react';
import { useApp } from '../../app/store';
import type { GameView } from '../../api';
import { Button } from '../../components/Button';
import { plural } from '../../lib/format';
import { dur, ease } from '../../lib/motion';

/** Short status for the "Where are the saves?" row. */
export function locationStatus(game: Pick<GameView, 'roots'>): string {
  return game.roots.length > 0 ? `Found · ${plural(game.roots.length, 'folder')}` : 'Not found yet';
}

/** One collapsed row that answers "Where are the saves?" and opens to the folder list. */
export function SaveLocations({ game }: { game: GameView }) {
  const { api } = useApp();
  const [open, setOpen] = useState(false);
  const found = game.roots.length > 0;
  return (
    <div className="locations">
      <button type="button" className="locations-toggle" aria-expanded={open} disabled={!found} onClick={() => setOpen((o) => !o)}>
        <span className="locations-title">Where are the saves?</span>
        <span className={`locations-status${found ? '' : ' faint'}`}>{locationStatus(game)}</span>
        {found && <ChevronDown size={14} className={`chevron${open ? ' is-open' : ''}`} />}
      </button>
      <AnimatePresence initial={false}>
        {open && found && (
          <motion.div
            className="locations-list"
            initial={{ height: 0, opacity: 0 }}
            animate={{ height: 'auto', opacity: 1, transition: { duration: dur.slow, ease } }}
            exit={{ height: 0, opacity: 0, transition: { duration: dur.med, ease } }}
          >
            <div className="locations-inner">
              {game.roots.map((r) => (
                <div className="location" key={r.path}>
                  <span className="mono selectable location-path" title={r.template}>
                    {r.path}
                  </span>
                  <Button size="sm" variant="ghost" label="Open folder" icon={<FolderOpen size={14} />} onClick={() => api.openPath(r.path)} />
                </div>
              ))}
              {game.registryKeys.length > 0 && <div className="faint location-note">Also includes {plural(game.registryKeys.length, 'registry key')}.</div>}
            </div>
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}
