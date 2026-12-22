import { useEffect, useState } from 'react';
import { FolderOpen, FolderPlus, RefreshCw } from 'lucide-react';
import { useApp } from '../../app/store';
import type { SecondPlaceStatus, Settings } from '../../api';
import { Button } from '../../components/Button';
import { errorText } from '../../lib/errors';
import { secondPlaceText } from '../../lib/secondPlace';

/** A second folder that gets a copy of every backup. */
export function SecondPlace({ onChange }: { onChange(settings: Settings): void }) {
  const { api, toast } = useApp();
  const [status, setStatus] = useState<SecondPlaceStatus | null>(null);

  useEffect(() => {
    let live = true;
    const load = () =>
      api.secondPlaceStatus().then(
        (s) => live && setStatus(s),
        () => {},
      );
    load();
    const off = api.onSecondPlace(load);
    // "2 min ago" goes on counting.
    const timer = window.setInterval(load, 60_000);
    return () => {
      live = false;
      off();
      window.clearInterval(timer);
    };
  }, [api]);

  const use = async (picked: string | null) => {
    try {
      onChange(await api.setSecondPlace(picked));
      setStatus(await api.secondPlaceStatus());
    } catch (e) {
      toast({ tone: 'danger', title: picked ? "That folder can't be used" : 'Setting not saved', detail: errorText(e) });
    }
  };
  const choose = async () => {
    const dir = await api.pickFolder('Choose a second place for your backups');
    if (dir) use(dir);
  };

  return (
    <div className="second-place">
      <div>
        <h4>Second place</h4>
        <p className="settings-note">Every backup is also copied here. Pick another drive, so a broken drive doesn't take your backups with it.</p>
      </div>
      {!status ? (
        <Button size="sm" icon={<FolderPlus size={14} />} onClick={choose}>
          Choose folder…
        </Button>
      ) : (
        <>
          <div className="path-row">
            <span className="mono selectable truncate">{status.dir}</span>
            <Button
              size="sm"
              variant="ghost"
              label="Open folder"
              icon={<FolderOpen size={14} />}
              disabled={!status.available}
              onClick={() => api.openPath(status.dir)}
            />
            <Button size="sm" onClick={choose}>
              Change…
            </Button>
          </div>
          <div className="second-place-foot">
            <p className={`settings-note${status.error ? ' is-danger' : ''}`} role="status">
              {secondPlaceText(status)}
            </p>
            <Button size="sm" variant="ghost" icon={<RefreshCw size={14} />} disabled={status.copying} onClick={() => api.copyToSecondPlace()}>
              Copy now
            </Button>
            <Button size="sm" variant="ghost" onClick={() => use(null)}>
              Stop using it
            </Button>
          </div>
          {status.sameDrive && <p className="settings-note is-warning">This is the same drive as your backups folder. It won't help if that drive breaks.</p>}
        </>
      )}
    </div>
  );
}
