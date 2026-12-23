import { useState } from 'react';
import { CircleCheck, Download } from 'lucide-react';
import type { GameView } from '../../api';
import { useApp } from '../../app/store';
import { Cover } from '../../components/Cover';
import { formatRelative } from '../../lib/format';
import { useNotices } from '../notifications/useNotices';
import { useUpdates } from '../updates/useUpdates';
import { Hints } from './Hints';
import { useConsole } from './consoleContext';
import { useButtons } from './useButtons';

/** What needs an answer or a press: the same notifications as on the desktop. */
export function AlertsScreen() {
  const { backup, backingUp, update } = useApp();
  const { fx, back, open, openMenu } = useConsole();
  const n = useNotices();
  const { install, installing } = useUpdates();
  const [cleared, setCleared] = useState(false);
  const clear = () => {
    if (!n.count) return fx('edge');
    fx('toggle');
    n.clear();
    setCleared(true);
  };
  const nav = useButtons<HTMLElement>({ name: 'notices', on: { b: back, menu: openMenu, y: clear } });
  const canInstall = update !== null && !update.portable;

  const row = (g: GameView, detail: string, value: string | undefined, run: () => void) => (
    <button key={g.key} className="console-item has-cover" data-nav data-id={g.key} tabIndex={-1} onClick={run}>
      <span className="console-thumb">
        <Cover game={g} eager />
      </span>
      <span className="console-item-text">
        {g.title}
        <small>{detail}</small>
      </span>
      {value && <span className="console-item-value">{value}</span>}
    </button>
  );
  const openGame = (g: GameView) => open({ id: 'game', key: g.key });
  const backUp = async (g: GameView) => {
    if (backingUp.has(g.key)) return;
    fx('select');
    fx((await backup(g)) === 'failed' ? 'error' : 'switch');
  };

  return (
    <>
      <section className="console-scroll console-page is-narrow" data-scroll {...nav}>
        <h1 className="console-page-title">Notifications</h1>
        {n.count === 0 && !canInstall && (
          <p className="console-text console-calm">
            <CircleCheck aria-hidden="true" />
            {cleared || n.hidden > 0 ? 'All cleared. A game shows up here again when its saves change.' : "Every game's saves are backed up."}
          </p>
        )}
        {canInstall && (
          <div className="console-list">
            <button className="console-item" data-nav data-id="update" tabIndex={-1} onClick={() => (fx('select'), install())}>
              <Download aria-hidden="true" />
              <span className="console-item-text">
                Checkpoint {update.version} is ready
                <small>{installing ? 'Installing. Checkpoint restarts by itself.' : 'Installs it and restarts Checkpoint.'}</small>
              </span>
              {!installing && <span className="console-item-value">Install</span>}
            </button>
          </div>
        )}
        {n.review.length > 0 && (
          <div className="console-list">
            <h2 className="console-heading">Which save is this?</h2>
            {n.review.map((g) => row(g, 'Pick which save is in its folder', undefined, () => openGame(g)))}
          </div>
        )}
        {n.backup.length > 0 && (
          <div className="console-list">
            <h2 className="console-heading">Needs a backup</h2>
            {n.backup.length > 1 && (
              <button className="console-item" data-nav data-id="all" tabIndex={-1} onClick={() => !n.backingUpAll && (fx('select'), n.backUpAll())}>
                <span className="console-item-text">{n.backingUpAll ? 'Backing up' : `Back up all ${n.backup.length}`}</span>
              </button>
            )}
            {n.backup.map((g) =>
              row(
                g,
                g.status === 'neverBackedUp' ? 'Never backed up' : `Saved ${formatRelative(g.lastModified)}, not backed up yet`,
                backingUp.has(g.key) ? 'Backing up' : 'Back up',
                () => backUp(g),
              ),
            )}
          </div>
        )}
        {n.restore.length > 0 && (
          <div className="console-list">
            <h2 className="console-heading">Ready to restore</h2>
            {n.restore.map((g) => row(g, 'Its saves are not on this PC, but there is a backup', undefined, () => open({ id: 'backups', key: g.key })))}
          </div>
        )}
      </section>
      <Hints
        hints={[
          { action: 'a', label: 'Select' },
          n.count > 0 && { action: 'y', label: 'Clear all', run: clear },
          { action: 'b', label: 'Back', run: back },
          { action: 'menu', label: 'Menu', run: openMenu },
        ]}
      />
    </>
  );
}
