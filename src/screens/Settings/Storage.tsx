import { useEffect, useState } from 'react';
import { Eraser, ShieldCheck } from 'lucide-react';
import { useApp, useProgress } from '../../app/store';
import type { CheckReport, StorageReport } from '../../api';
import { Button } from '../../components/Button';
import { ProgressBar } from '../../components/ProgressBar';
import { errorText } from '../../lib/errors';
import { formatBytes, formatDateTime, plural } from '../../lib/format';

const SHOWN = 5;

/** What the backups take on disk, the games that take the most, freeing space and checking every backup. */
export function Storage() {
  const { api, lib, toast } = useApp();
  const progress = useProgress();
  const [report, setReport] = useState<StorageReport | null>(null);
  const [all, setAll] = useState(false);
  const [busy, setBusy] = useState<'free' | 'check' | null>(null);
  const [checked, setChecked] = useState<CheckReport | null>(null);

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
    setBusy('free');
    try {
      const freed = await api.freeUpSpace();
      toast(
        freed > 0
          ? { tone: 'success', title: `${formatBytes(freed)} freed`, detail: 'Older automatic backups were removed.' }
          : { tone: 'info', title: 'Nothing to free up', detail: 'Your backups already take as little space as they can with these settings.' },
      );
    } catch (e) {
      toast({ tone: 'danger', title: "Couldn't free up space", detail: errorText(e) });
    } finally {
      setBusy(null);
    }
  };
  const check = async () => {
    setBusy('check');
    setChecked(null);
    try {
      setChecked(await api.checkBackups());
    } catch (e) {
      toast({ tone: 'danger', title: "Couldn't check the backups", detail: errorText(e) });
    } finally {
      setBusy(null);
    }
  };

  if (!report) return null;
  const versions = report.games.reduce((n, g) => n + g.versions, 0);
  const rows = all ? report.games : report.games.slice(0, SHOWN);
  const at = busy === 'check' && progress?.op === 'check' ? progress : null;

  return (
    <div className="storage">
      <span>
        <strong>{formatBytes(report.total)}</strong>{' '}
        <span className="muted">
          in {plural(versions, 'backup')} of {plural(report.games.length, 'game')}
        </span>
      </span>
      {rows.length > 0 && (
        <ul className="storage-list" aria-label="Space used by each game">
          {rows.map((g) => (
            <li key={g.gameKey}>
              <span className="truncate">{g.title}</span>
              <span className="faint">{plural(g.versions, 'backup')}</span>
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
      {busy === 'check' ? (
        <div className="work" role="status">
          <span>Reading every backup back{at ? `, ${at.done} of ${at.total}` : ''}…</span>
          <ProgressBar value={at ? at.done / Math.max(1, at.total) : null} label="Checking backups" />
        </div>
      ) : (
        <div className="button-row">
          <Button icon={<ShieldCheck size={16} />} onClick={check} disabled={busy !== null || versions === 0}>
            Check backups
          </Button>
          <Button variant="ghost" icon={<Eraser size={16} />} onClick={freeUp} loading={busy === 'free'} disabled={busy !== null || versions === 0}>
            Free up space
          </Button>
        </div>
      )}
      {checked && <CheckResult report={checked} />}
    </div>
  );
}

function CheckResult({ report }: { report: CheckReport }) {
  const mended = report.mended > 0 && ` ${plural(report.mended, 'damaged backup')} mended from the second place.`;
  if (report.damaged.length === 0) {
    return (
      <p className="settings-note tone-success" role="status">
        All {plural(report.checked, 'backup')} can be restored.{mended}
      </p>
    );
  }
  return (
    <div className="callout callout-danger" role="alert">
      <div className="check-result">
        <p>
          {report.damaged.length} of {plural(report.checked, 'backup')} can't be restored completely.{mended} Back up these games again, and check the drive for
          errors.
        </p>
        <ul>
          {report.damaged.map((b) => (
            <li key={b.id}>
              <strong>{b.title}</strong> · {formatDateTime(b.created)}
            </li>
          ))}
        </ul>
      </div>
    </div>
  );
}
