import { useEffect, useState } from 'react';
import { Eraser } from 'lucide-react';
import { useApp } from '../../app/store';
import type { StorageReport } from '../../api';
import { Button } from '../../components/Button';
import { formatBytes, plural } from '../../lib/format';
import { errorText } from '../../lib/errors';

const SHOWN = 5;

/** What the history takes on disk, the games that take the most, and Free up space. */
export function Storage() {
  const { api, lib, toast } = useApp();
  const [report, setReport] = useState<StorageReport | null>(null);
  const [all, setAll] = useState(false);
  const [freeing, setFreeing] = useState(false);

  // Reload whenever the library changes (backups made, versions removed).
  useEffect(() => {
    let live = true;
    api
      .storageReport()
      .then((r) => live && setReport(r))
      .catch(() => live && setReport(null));
    return () => {
      live = false;
    };
  }, [api, lib]);

  const freeUp = async () => {
    setFreeing(true);
    try {
      const freed = await api.freeUpSpace();
      toast(
        freed > 0
          ? { tone: 'success', title: `${formatBytes(freed)} freed`, detail: 'Older versions were thinned out. Pinned versions and safety copies were kept.' }
          : { tone: 'info', title: 'Nothing to free up', detail: 'Your history is already as small as it can be with these settings.' },
      );
    } catch (e) {
      toast({ tone: 'danger', title: "Couldn't free up space", detail: errorText(e) });
    } finally {
      setFreeing(false);
    }
  };

  if (!report) return null;
  const versions = report.games.reduce((n, g) => n + g.versions, 0);
  const biggest = report.games[0]?.bytes || 1;
  const rows = all ? report.games : report.games.slice(0, SHOWN);

  return (
    <div className="storage">
      <dl className="facts facts-inline">
        <div>
          <dt>Used</dt>
          <dd>{formatBytes(report.total)}</dd>
        </div>
        <div>
          <dt>Versions</dt>
          <dd>
            {versions} <span className="faint">of {plural(report.games.length, 'game')}</span>
          </dd>
        </div>
        <div className="facts-action">
          <dt className="sr-only">Free up space</dt>
          <dd>
            <Button size="sm" icon={<Eraser size={14} />} onClick={freeUp} loading={freeing} disabled={versions === 0}>
              Free up space
            </Button>
          </dd>
        </div>
      </dl>
      {rows.length > 0 && (
        <ul className="storage-list" aria-label="Space used by each game">
          {rows.map((g) => (
            <li key={g.gameKey}>
              <span className="truncate">{g.title}</span>
              <span className="faint">{plural(g.versions, 'version')}</span>
              <span className="storage-bar" aria-hidden="true">
                <span style={{ width: `${Math.max(2, (g.bytes / biggest) * 100)}%` }} />
              </span>
              <span className="storage-size">{formatBytes(g.bytes)}</span>
            </li>
          ))}
        </ul>
      )}
      {report.games.length > SHOWN && (
        <button className="link-btn" onClick={() => setAll((a) => !a)}>
          {all ? 'Show fewer' : `Show all ${report.games.length} games`}
        </button>
      )}
      <p className="settings-note">
        Files that didn't change between versions are kept once, so a new version only takes the space of what changed. Free up space thins out older versions
        of every game; pinned versions and safety copies stay.
      </p>
    </div>
  );
}
