import { useEffect, useState } from 'react';
import { AnimatePresence, motion } from 'motion/react';
import { Download, FolderOpen, RefreshCw, ScrollText, Sparkles, Trash2 } from 'lucide-react';
import { useApp } from '../../app/store';
import type { AppInfo } from '../../api';
import { Button } from '../../components/Button';
import { ProgressButton, useDoneFlash } from '../../components/ProgressButton';
import { Switch } from '../../components/Switch';
import { UpdateDot } from '../../components/UpdateDot';
import { showWhatsNew } from '../../features/whatsNew/WhatsNew';
import { errorText } from '../../lib/errors';
import { dur, ease } from '../../lib/motion';
import { Section, type SettingsProps } from './Section';

/** Starting, updates, the activity list and the app itself. */
export function GeneralSettings({ s, save, setS }: SettingsProps) {
  const { api, toast, navigate } = useApp();
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [autostart, setAutostart] = useState(false);

  useEffect(() => {
    api.appInfo().then(setInfo);
    api.getAutostart().then(setAutostart, () => {});
  }, [api]);

  const toggleAutostart = async (on: boolean) => {
    try {
      setAutostart(await api.setAutostart(on));
      setS(await api.getSettings());
    } catch (e) {
      toast({ tone: 'danger', title: 'Setting not saved', detail: errorText(e) });
    }
  };
  const uninstall = () => api.openUninstaller().catch((e) => toast({ tone: 'danger', title: "Couldn't open the uninstaller", detail: errorText(e) }));

  return (
    <>
      <Section title="Starting" desc="Checkpoint keeps your saves backed up only while it runs, in its window or in the tray.">
        <Switch
          id="autostart"
          checked={autostart}
          onChange={toggleAutostart}
          label="Start with Windows"
          hint="Starts in the tray, so your games are backed up without opening it."
        />
        <Switch
          id="tray"
          checked={s.tray}
          onChange={(v) => save({ ...s, tray: v })}
          label="Keep running in the tray"
          hint="Closing the window hides it. Quit from the tray icon."
        />
      </Section>

      <Section title="Updates" desc={info ? `You have version ${info.version}.` : undefined}>
        <Updates version={info?.version} />
        <Switch
          id="auto-update"
          checked={s.autoUpdateCheck}
          onChange={(v) => save({ ...s, autoUpdateCheck: v })}
          label="Check for updates automatically"
          hint="When Checkpoint starts and once a day. You choose when to install."
        />
      </Section>

      <Section title="Activity" desc="Everything Checkpoint did: backups, restores, and any problems with what to do about them.">
        <div className="button-row">
          <Button icon={<ScrollText size={16} />} onClick={() => navigate('activity')}>
            Open activity
          </Button>
          {info && (
            <Button variant="ghost" icon={<FolderOpen size={16} />} onClick={() => api.openPath(info.dataDir)}>
              Open app data
            </Button>
          )}
        </div>
      </Section>

      {info?.canUninstall && (
        <Section title="Uninstall" desc="Removes Checkpoint from this PC. You choose whether your backups stay.">
          <Button icon={<Trash2 size={16} />} onClick={uninstall}>
            Uninstall Checkpoint…
          </Button>
        </Section>
      )}
    </>
  );
}

function Updates({ version }: { version?: string }) {
  const { api, toast, update, setUpdate } = useApp();
  const [checking, setChecking] = useState(false);
  const [installing, setInstalling] = useState(false);
  const [progress, setProgress] = useState<number | null>(null);
  const [flash, showFlash] = useDoneFlash();

  const check = async () => {
    setChecking(true);
    try {
      const u = await api.checkUpdate();
      setUpdate(u);
      if (!u) toast({ tone: 'success', title: 'Checkpoint is up to date', detail: version && `Version ${version}` });
    } catch (e) {
      toast({ tone: 'danger', title: "Couldn't check for updates", detail: errorText(e) });
    } finally {
      setChecking(false);
    }
  };
  const install = async () => {
    setInstalling(true);
    setProgress(null);
    const off = api.onUpdateProgress((p) => setProgress(p.total ? p.done / p.total : null));
    try {
      await api.installUpdate();
      showFlash('success');
    } catch (e) {
      showFlash('error');
      toast({ tone: 'danger', title: 'The update was not installed', detail: errorText(e) });
    } finally {
      off();
      setInstalling(false);
    }
  };

  return (
    <>
      <AnimatePresence initial={false}>
        {update && (
          <motion.div
            className="update-row"
            initial={{ opacity: 0, height: 0 }}
            animate={{ opacity: 1, height: 'auto', transition: { duration: dur.slow, ease } }}
            exit={{ opacity: 0, height: 0, transition: { duration: dur.fast } }}
          >
            <div className="update-row-inner">
              <div className="update-text">
                <strong>
                  <UpdateDot /> Version {update.version} is ready
                </strong>
                {update.portable && <span className="muted">This copy is portable. Download the new version and replace this file.</span>}
                {update.notes && <span className="muted">{update.notes}</span>}
              </div>
              {update.portable ? (
                <Button variant="primary" icon={<Download size={16} />} onClick={() => api.openReleasesPage()}>
                  Download
                </Button>
              ) : (
                <ProgressButton
                  phase={installing ? 'running' : (flash ?? 'idle')}
                  progress={progress}
                  icon={<Download size={16} />}
                  runningLabel={`Downloading version ${update.version}`}
                  doneLabel="Restarting"
                  onClick={install}
                >
                  Install and restart
                </ProgressButton>
              )}
            </div>
          </motion.div>
        )}
      </AnimatePresence>
      <div className="button-row">
        <Button icon={<RefreshCw size={16} />} onClick={check} loading={checking} disabled={installing}>
          Check for updates
        </Button>
        <Button variant="ghost" icon={<Sparkles size={16} />} onClick={showWhatsNew}>
          About this update
        </Button>
      </div>
    </>
  );
}
