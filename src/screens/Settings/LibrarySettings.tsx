import { useEffect, useState } from 'react';
import { FileText, Plus, RefreshCw, X } from 'lucide-react';
import { useApp } from '../../app/store';
import type { AppInfo, RemovedGame } from '../../api';
import { Button } from '../../components/Button';
import { Switch } from '../../components/Switch';
import { errorText } from '../../lib/errors';
import { formatRelative } from '../../lib/format';
import { Section, type SettingsProps } from './Section';

/** Which games show, with which images, and how their saves are found. */
export function LibrarySettings({ s, save }: SettingsProps) {
  const { api, toast, refresh, scan } = useApp();
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [removed, setRemoved] = useState<RemovedGame[]>([]);
  const [checking, setChecking] = useState(false);

  useEffect(() => {
    api.appInfo().then(setInfo);
    api.listRemoved().then(setRemoved);
  }, [api]);

  const addRoot = async () => {
    const dir = await api.pickFolder('Choose a folder that contains games');
    if (dir && !s.scanRoots.includes(dir)) {
      await save({ ...s, scanRoots: [...s.scanRoots, dir] }, 'Folder added. Scanning…');
      scan();
    }
  };
  const bringBack = async (r: RemovedGame) => {
    try {
      await api.restoreRemoved(r.key);
      setRemoved(await api.listRemoved());
      toast({ tone: 'success', title: `${r.title} is back`, detail: 'It shows in the library again if it is still on this PC.' });
      refresh();
    } catch (e) {
      toast({ tone: 'danger', title: "Couldn't bring the game back", detail: errorText(e) });
    }
  };
  const checkDatabase = async () => {
    setChecking(true);
    try {
      const n = await api.updateManifest();
      toast({ tone: 'success', title: 'Save database up to date', detail: `${n.toLocaleString()} games` });
      setInfo(await api.appInfo());
    } catch (e) {
      toast({ tone: 'danger', title: "Couldn't update the save database", detail: errorText(e) });
    } finally {
      setChecking(false);
    }
  };

  return (
    <>
      <Section title="Game folders" desc="Checkpoint checks common game folders on every drive. Add folders where you keep games installed outside a launcher.">
        {s.scanRoots.length > 0 && (
          <div className="roots">
            {s.scanRoots.map((r) => (
              <div className="path-row" key={r}>
                <span className="path selectable truncate">{r}</span>
                <Button
                  size="sm"
                  variant="ghost"
                  label="Remove folder"
                  icon={<X size={14} />}
                  onClick={() => save({ ...s, scanRoots: s.scanRoots.filter((x) => x !== r) })}
                />
              </div>
            ))}
          </div>
        )}
        <div className="button-row">
          <Button icon={<Plus size={16} />} onClick={addRoot}>
            Add folder…
          </Button>
          {info && (
            <Button variant="ghost" icon={<FileText size={16} />} onClick={() => api.openPath(`${info.dataDir}\\scan-report.txt`)}>
              Show scan report
            </Button>
          )}
        </div>
        <p className="settings-note">
          A game counts as installed when its folder has the game's program in it. The scan report lists every folder checked and what was found.
        </p>
      </Section>

      <Section title="Artwork" desc="To use your own image, right-click a game's cover or banner.">
        <Switch
          id="art"
          checked={s.downloadArt}
          onChange={(v) => save({ ...s, downloadArt: v })}
          label="Find missing covers and banners online"
          hint="Searches Steam and GOG. Only the game's name or store ID is sent."
        />
      </Section>

      <Section
        title="Save database"
        desc="Where known games keep their saves, from the open Ludusavi project (MIT license), sourced from PCGamingWiki. Updated every time Checkpoint starts."
      >
        <div className="button-row">
          <Button icon={<RefreshCw size={16} />} onClick={checkDatabase} loading={checking}>
            Check for database updates
          </Button>
        </div>
        {info && (
          <p className="settings-note">
            {info.manifestGames.toLocaleString()} games{info.manifestChecked ? `, checked ${formatRelative(info.manifestChecked)}` : ', the list Checkpoint came with'}.
          </p>
        )}
      </Section>

      <Section title="Removed games" desc="Games you took out of the library. Their saves and backups were never touched.">
        {removed.length === 0 ? (
          <span className="faint">No removed games.</span>
        ) : (
          <div className="roots">
            {removed.map((r) => (
              <div className="path-row" key={r.key}>
                <span className="truncate removed-title">
                  {r.title}
                  <span className="faint">
                    {' '}
                    · {r.permanent ? 'Removed permanently' : 'Removed'} {formatRelative(r.at)}
                  </span>
                </span>
                <Button size="sm" variant="ghost" onClick={() => bringBack(r)}>
                  Bring back
                </Button>
              </div>
            ))}
          </div>
        )}
      </Section>
    </>
  );
}
