import { AnimatePresence, motion } from 'motion/react';
import { FolderOpen, FolderPlus, Info, RotateCcw, Save, Trash2 } from 'lucide-react';
import { useApp } from '../../app/store';
import type { GameView } from '../../api';
import { Button } from '../../components/Button';
import { StatusText } from '../../components/StatusDot';
import { formatBytes, formatRelative, plural, statusLine, statusTone, storeName } from '../../lib/format';
import { dur, ease, stagger } from '../../lib/motion';
import { useBackups } from '../../features/backups/useBackups';
import { BackupRow } from '../../features/backups/BackupRow';

function explain(g: GameView): string {
  switch (g.status) {
    case 'protected':
      return `Your saves match the backup from ${formatRelative(g.lastBackup)}.`;
    case 'changed':
      return `Saves changed ${formatRelative(g.lastModified)}. The latest backup is from ${formatRelative(g.lastBackup)}.`;
    case 'neverBackedUp':
      return `${plural(g.fileCount, 'save file')} found. None are backed up yet.`;
    case 'restorable':
      return 'There are no saves for this game on this PC. Restore a backup to pick up where you left off.';
    case 'noSaves':
      return "Checkpoint couldn't find save files for this game. If you know where they are, add the folder.";
  }
}

export function GameDetail({ game }: { game: GameView }) {
  const { backup, backingUp, openRestore, openAddGame, api, confirm, toast, refresh } = useApp();
  const { list } = useBackups(game.key);
  const busy = backingUp.has(game.key);
  const latest = list?.[0];
  const hasSaves = game.fileCount > 0;

  const restoreLatest = () => latest && openRestore({ archive: latest.path, mode: 'vault', gameKey: game.key });
  const addFolder = () => openAddGame({ key: game.key, title: game.title });
  const removeCustom = async () => {
    const ok = await confirm({
      title: `Remove ${game.title}?`,
      body: 'Checkpoint will stop tracking the folders you added. Backups in the vault and the save files on disk stay where they are.',
      confirmLabel: 'Remove from library',
      danger: true,
    });
    if (!ok) return;
    try {
      await api.removeCustomGame(game.key);
      refresh();
    } catch (e) {
      toast({ tone: 'danger', title: 'Could not remove game', detail: String(e) });
    }
  };

  const primary =
    game.status === 'restorable' ? (
      <Button variant="primary" icon={<RotateCcw size={16} />} onClick={restoreLatest} disabled={!latest}>
        Restore latest backup
      </Button>
    ) : game.status === 'noSaves' ? (
      <Button variant="primary" icon={<FolderPlus size={16} />} onClick={addFolder}>
        Add save folder
      </Button>
    ) : (
      <Button variant="primary" icon={<Save size={16} />} loading={busy} onClick={() => backup(game)}>
        {busy ? 'Backing up…' : 'Back up now'}
      </Button>
    );

  return (
    <AnimatePresence mode="wait" initial={false}>
      <motion.section
        key={game.key}
        className="detail"
        aria-label={`${game.title} details`}
        initial={{ opacity: 0, y: 4 }}
        animate={{ opacity: 1, y: 0, transition: { duration: dur.slow, ease } }}
        exit={{ opacity: 0, transition: { duration: dur.fast, ease } }}
      >
        <div className="detail-info">
          <div className="detail-source">
            <span>{storeName(game.store)}</span>
            {game.installed && game.store !== 'manual' && <span className="faint">· Installed</span>}
          </div>
          <h2 className="detail-title">{game.title}</h2>
          <StatusText tone={statusTone(game.status)}>{statusLine(game)}</StatusText>
          <p className="detail-explain">{explain(game)}</p>

          <div className="detail-actions">
            {primary}
            {game.status !== 'restorable' && (
              <Button icon={<RotateCcw size={16} />} onClick={restoreLatest} disabled={!latest}>
                Restore…
              </Button>
            )}
            {game.status !== 'noSaves' && (
              <Button variant="ghost" icon={<FolderPlus size={16} />} onClick={addFolder}>
                Add folder
              </Button>
            )}
            {game.custom && game.store === 'manual' && (
              <Button variant="ghost" label="Remove from library" icon={<Trash2 size={16} />} onClick={removeCustom} />
            )}
          </div>

          {hasSaves && (
            <dl className="facts">
              <div>
                <dt>Save size</dt>
                <dd>{formatBytes(game.size)}</dd>
              </div>
              <div>
                <dt>Files</dt>
                <dd>{game.fileCount}</dd>
              </div>
              <div>
                <dt>Last saved</dt>
                <dd>{formatRelative(game.lastModified)}</dd>
              </div>
              <div>
                <dt>Versions</dt>
                <dd>{game.backupCount}</dd>
              </div>
            </dl>
          )}

          {game.roots.length > 0 && (
            <div className="locations">
              <h3 className="section-label">Save location{game.roots.length > 1 ? 's' : ''}</h3>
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
          )}

          {game.store === 'xbox' && (
            <div className="callout callout-info">
              <Info size={16} />
              <span>
                Xbox app saves live in a protected container. Restoring works reliably on this PC with the same Microsoft account.
              </span>
            </div>
          )}
        </div>

        <div className="detail-versions">
          <div className="versions-head">
            <h3 className="section-label">Versions</h3>
            {list && list.length > 0 && <span className="faint">{plural(list.length, 'backup')}</span>}
          </div>
          {list === null ? (
            <div className="versions-skeleton" aria-hidden="true">
              {[0, 1, 2].map((i) => (
                <div key={i} className="skeleton-row" />
              ))}
            </div>
          ) : list.length === 0 ? (
            <div className="versions-empty">
              <span className="marker">NO BACKUPS YET</span>
              <p>{hasSaves ? 'Back up now to keep a copy you can restore anytime.' : 'Backups of this game will show up here.'}</p>
            </div>
          ) : (
            <div className="versions-list">
              {list.map((b, i) => (
                <motion.div key={b.id} {...stagger(i)}>
                  <BackupRow entry={b} latest={i === 0} />
                </motion.div>
              ))}
            </div>
          )}
        </div>
      </motion.section>
    </AnimatePresence>
  );
}
