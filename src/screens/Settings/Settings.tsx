import { useEffect, useState } from 'react';
import { useApp } from '../../app/store';
import type { Settings } from '../../api';
import { Segmented } from '../../components/Segmented';
import { errorText } from '../../lib/errors';
import { BackupSettings } from './BackupSettings';
import { ConsoleSettings } from './ConsoleSettings';
import { GeneralSettings } from './GeneralSettings';
import { LibrarySettings } from './LibrarySettings';

type Tab = 'general' | 'backups' | 'library' | 'console';

const TABS: { value: Tab; label: string }[] = [
  { value: 'general', label: 'General' },
  { value: 'backups', label: 'Backups' },
  { value: 'library', label: 'Library' },
  { value: 'console', label: 'Console and overlay' },
];

/** The tab shown last, so coming back from another page lands on it. */
let lastTab: Tab = 'general';

export function SettingsScreen() {
  const { api, toast, refresh, consoleMode } = useApp();
  const [s, setS] = useState<Settings | null>(null);
  const [tab, setTab] = useState<Tab>(lastTab);

  // Console mode has settings of its own that change the same file.
  useEffect(() => {
    if (!consoleMode) api.getSettings().then(setS);
  }, [api, consoleMode]);

  const save = async (next: Settings, message?: string) => {
    const prev = s;
    setS(next);
    try {
      setS(await api.saveSettings(next));
      if (message) toast({ tone: 'success', title: message });
      if (next.scanRoots !== prev?.scanRoots || next.downloadArt !== prev?.downloadArt) refresh();
    } catch (e) {
      setS(prev);
      toast({ tone: 'danger', title: 'Setting not saved', detail: errorText(e) });
    }
  };

  const show = (next: Tab) => {
    lastTab = next;
    setTab(next);
  };
  const props = s && { s, save, setS };

  return (
    <div className="settings">
      <header className="page-head">
        <h1>Settings</h1>
      </header>
      <Segmented id="settings" label="Settings" options={TABS} value={tab} onChange={show} />
      {props && tab === 'general' && <GeneralSettings {...props} />}
      {props && tab === 'backups' && <BackupSettings {...props} />}
      {props && tab === 'library' && <LibrarySettings {...props} />}
      {props && tab === 'console' && <ConsoleSettings {...props} />}
    </div>
  );
}
