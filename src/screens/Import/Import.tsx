import { useEffect, useState } from 'react';
import { BackToSettings } from '../Settings/BackToSettings';
import { AnimatePresence, motion } from 'motion/react';
import { FileArchive, FolderSearch, RotateCcw, Settings2, Upload, X } from 'lucide-react';
import { useApp } from '../../app/store';
import { inTauri, type ActivityEntry, type BundleInfo } from '../../api';
import { Button } from '../../components/Button';
import { formatBytes, formatRelative, plural } from '../../lib/format';
import { dur, ease, stagger } from '../../lib/motion';
import { errorText } from '../../lib/errors';

export function Import() {
  const { api, openFile, bundlePath, setBundlePath, toast, backupsVersion } = useApp();
  const [over, setOver] = useState(false);
  const [recent, setRecent] = useState<ActivityEntry[]>([]);

  const start = (paths: string[]) => {
    const archive = paths.find((p) => p.toLowerCase().endsWith('.checkpoint'));
    if (!archive) {
      toast({ tone: 'danger', title: 'That’s not a Checkpoint file', detail: 'Drop a file that ends in .checkpoint.' });
      return;
    }
    if (paths.length > 1) toast({ tone: 'info', title: 'One archive at a time', detail: `Starting with ${archive.split(/[\\/]/).pop()}` });
    openFile(archive);
  };

  // Native drag and drop (Tauri gives real paths).
  useEffect(
    () =>
      api.onFileDrop((paths, kind) => {
        if (kind === 'over') setOver(true);
        else if (kind === 'leave') setOver(false);
        else {
          setOver(false);
          start(paths);
        }
      }),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [api],
  );

  useEffect(() => {
    api.getActivity().then((a) => setRecent(a.filter((e) => e.kind === 'import' || e.kind === 'restore').slice(0, 6)));
  }, [api, backupsVersion]);

  const choose = async () => {
    const p = await api.pickArchive();
    if (p) start([p]);
  };

  return (
    <div className="import">
      <BackToSettings />
      <header className="page-head">
        <div>
          <h1>Open a backup file</h1>
          <div className="page-sub">Bring saves over from another PC, a USB drive or an old installation.</div>
        </div>
      </header>

      <AnimatePresence>{bundlePath && <BundlePanel key={bundlePath} path={bundlePath} onClose={() => setBundlePath(null)} />}</AnimatePresence>

      <motion.button
        className={`dropzone${over ? ' is-over' : ''}`}
        onClick={choose}
        onDragOver={(e) => {
          if (!inTauri) {
            e.preventDefault();
            setOver(true);
          }
        }}
        onDragLeave={() => !inTauri && setOver(false)}
        onDrop={(e) => {
          if (inTauri) return;
          e.preventDefault();
          setOver(false);
          start([...e.dataTransfer.files].map((f) => f.name));
        }}
        animate={{ scale: over ? 1.01 : 1 }}
        transition={{ duration: 0.16 }}
      >
        <span className="dropzone-icon">{over ? <Upload size={26} /> : <FileArchive size={26} />}</span>
        <span className="dropzone-title">{over ? 'Drop to check the file' : 'Drop a .checkpoint file here'}</span>
        <span className="dropzone-sub">
          A backup of one game, or a backup file with many. Checkpoint checks every file and shows exactly what will change before anything is written.
        </span>
        <span className="btn btn-secondary dropzone-btn">
          <FolderSearch size={16} />
          <span>Choose file…</span>
        </span>
      </motion.button>

      <section className="import-steps" aria-label="How restoring works">
        <ol>
          <li>
            <strong>Identify.</strong> The file is matched to a game in your library, even if it came from a different store.
          </li>
          <li>
            <strong>Locate.</strong> Save folders are found on this PC; you can pick another folder for any of them.
          </li>
          <li>
            <strong>Check.</strong> Every file is listed as new, identical or replaced, with dates from both sides.
          </li>
          <li>
            <strong>Restore safely.</strong> Anything replaced is backed up first, and one click undoes the restore.
          </li>
        </ol>
      </section>

      {recent.length > 0 && (
        <section className="recent">
          <h3 className="section-label">Recent imports and restores</h3>
          {recent.map((e, i) => (
            <motion.div className="recent-row" key={e.id} {...stagger(i)}>
              <span className={`dot ${e.ok ? 'dot-success' : 'dot-danger'}`} />
              <span className="truncate">{e.title}</span>
              <span className="faint truncate" title={e.detail}>
                {e.ok ? e.detail : errorText(e.detail)}
              </span>
              <span className="faint">{formatRelative(e.at)}</span>
            </motion.div>
          ))}
        </section>
      )}
      <div className="sr-only" aria-live="polite">
        {over ? 'Release to check the file' : ''}
      </div>
    </div>
  );
}

/** A backup file from the Backup page: pick which games (and whether the settings) to restore. */
function BundlePanel({ path, onClose }: { path: string; onClose(): void }) {
  const { api, openRestore, toast, refresh, confirm } = useApp();
  const [info, setInfo] = useState<BundleInfo | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);

  useEffect(() => {
    api
      .inspectBundle(path)
      .then((i) => (i ? setInfo(i) : setError('This file holds one game. Drop it again to restore it.')))
      .catch((e) => setError(errorText(e)));
  }, [api, path]);

  const restoreGame = async (file: string) => {
    setBusy(file);
    try {
      openRestore({ archive: await api.extractBundleGame(path, file), mode: 'import' });
    } catch (e) {
      toast({ tone: 'danger', title: 'Could not open that game', detail: errorText(e) });
    } finally {
      setBusy(null);
    }
  };
  const restoreSettings = async () => {
    const ok = await confirm({
      title: 'Restore Checkpoint settings?',
      body: 'Settings and the games you added by hand go back to how they were in this backup file. Playtime, favorites and games you added since are kept.',
      confirmLabel: 'Restore settings',
    });
    if (!ok) return;
    setBusy('settings');
    try {
      await api.restoreBundleSettings(path);
      toast({ tone: 'success', title: 'Settings restored' });
      refresh();
    } catch (e) {
      toast({ tone: 'danger', title: 'Could not restore the settings', detail: errorText(e) });
    } finally {
      setBusy(null);
    }
  };

  const name = path.split(/[\\/]/).pop();
  return (
    <motion.section
      className="bundle-panel"
      initial={{ opacity: 0, y: 8 }}
      animate={{ opacity: 1, y: 0, transition: { duration: dur.slow, ease } }}
      exit={{ opacity: 0, y: 8, transition: { duration: dur.fast } }}
      aria-label="Backup file"
    >
      <header className="bundle-head">
        <div className="bundle-title">
          <strong className="truncate">{name}</strong>
          {info && (
            <span className="faint">
              {plural(info.games.length, 'game')}
              {info.hasSettings ? ' and settings' : ''} · made {formatRelative(info.created)} on {info.machine}
            </span>
          )}
        </div>
        <Button size="sm" variant="ghost" label="Close backup file" icon={<X size={14} />} onClick={onClose} />
      </header>
      {error && <div className="callout callout-danger">{error}</div>}
      {!info && !error && <div className="skeleton-line" style={{ width: '40%' }} />}
      {info && (
        <ul className="bundle-list">
          {info.games.map((g, i) => (
            <motion.li key={g.file} {...stagger(i)}>
              <span className="truncate">{g.title}</span>
              <span className="faint">
                {plural(g.fileCount, 'file')} · {formatBytes(g.size)} · {formatRelative(g.created)}
              </span>
              <Button size="sm" icon={<RotateCcw size={14} />} loading={busy === g.file} disabled={!!busy} onClick={() => restoreGame(g.file)}>
                Restore…
              </Button>
            </motion.li>
          ))}
          {info.hasSettings && (
            <motion.li {...stagger(info.games.length)}>
              <span>Checkpoint settings</span>
              <span className="faint">Settings, playtime, favorites and the games you added by hand</span>
              <Button size="sm" icon={<Settings2 size={14} />} loading={busy === 'settings'} disabled={!!busy} onClick={restoreSettings}>
                Restore…
              </Button>
            </motion.li>
          )}
        </ul>
      )}
    </motion.section>
  );
}
