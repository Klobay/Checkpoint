import { useEffect, useState } from 'react';
import { motion } from 'motion/react';
import { FileArchive, FolderSearch, Upload } from 'lucide-react';
import { useApp } from '../../app/store';
import { inTauri, type ActivityEntry } from '../../api';
import { formatRelative } from '../../lib/format';
import { stagger } from '../../lib/motion';
import { errorText } from '../../lib/errors';

export function Import() {
  const { api, openRestore, toast, backupsVersion } = useApp();
  const [over, setOver] = useState(false);
  const [recent, setRecent] = useState<ActivityEntry[]>([]);

  const start = (paths: string[]) => {
    const archive = paths.find((p) => p.toLowerCase().endsWith('.checkpoint'));
    if (!archive) {
      toast({ tone: 'danger', title: 'That’s not a Checkpoint archive', detail: 'Drop a file that ends in .checkpoint.' });
      return;
    }
    if (paths.length > 1) toast({ tone: 'info', title: 'One archive at a time', detail: `Starting with ${archive.split(/[\\/]/).pop()}` });
    openRestore({ archive, mode: 'import' });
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
      <header className="page-head">
        <div>
          <div className="marker">IMPORT</div>
          <h1>Restore from an archive</h1>
          <div className="page-sub">Bring saves over from another PC, a USB drive or an old installation.</div>
        </div>
      </header>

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
        <span className="dropzone-title">{over ? 'Drop to inspect the archive' : 'Drop a .checkpoint archive here'}</span>
        <span className="dropzone-sub">Checkpoint identifies the game, checks every file, and shows exactly what will change before anything is written.</span>
        <span className="btn btn-secondary dropzone-btn">
          <FolderSearch size={16} />
          <span>Choose archive…</span>
        </span>
      </motion.button>

      <section className="import-steps" aria-label="How restoring works">
        <ol>
          <li>
            <strong>Identify.</strong> The archive is matched to a game in your library, even if it came from a different store.
          </li>
          <li>
            <strong>Locate.</strong> Save folders are found on this PC; you can pick another folder for any of them.
          </li>
          <li>
            <strong>Review.</strong> Every file is listed as new, identical or replaced, with dates from both sides.
          </li>
          <li>
            <strong>Restore safely.</strong> Anything replaced is copied to the vault first, and one click undoes the restore.
          </li>
        </ol>
      </section>

      {recent.length > 0 && (
        <section className="recent">
          <h3 className="section-label">Recent imports and restores</h3>
          {recent.map((e, i) => (
            <motion.div className="recent-row" key={e.id} {...stagger(i)}>
              <span className={`dot ${e.ok ? 'dot-success' : 'dot-danger'}`} />
              <span>{e.title}</span>
              <span className="mono faint truncate" title={e.detail}>{e.ok ? e.detail : errorText(e.detail)}</span>
              <span className="faint">{formatRelative(e.at)}</span>
            </motion.div>
          ))}
        </section>
      )}
      <div className="sr-only" aria-live="polite">
        {over ? 'Release to inspect the archive' : ''}
      </div>
    </div>
  );
}
