import { useEffect, useState, type ReactNode } from 'react';
import { AnimatePresence, motion } from 'motion/react';
import { DatabaseBackup, Download, FileDown, FileText, FolderOpen, Plus, RefreshCw, ScrollText, Sparkles, X } from 'lucide-react';
import { useApp } from '../../app/store';
import type { AppInfo, RemovedGame, Settings } from '../../api';
import { Button } from '../../components/Button';
import { Switch } from '../../components/Switch';
import { Select } from '../../components/Select';
import { formatRelative } from '../../lib/format';
import { errorText } from '../../lib/errors';
import { dur, ease } from '../../lib/motion';
import { ProgressButton, useDoneFlash } from '../../components/ProgressButton';
import { UpdateDot } from '../../components/UpdateDot';
import { SecondPlace } from './SecondPlace';
import { Storage } from './Storage';
import { ShortcutField } from './ShortcutField';
import { PAD_COMBOS, padComboLabel } from '../../lib/overlaySettings';
import { showWhatsNew } from '../../features/whatsNew/WhatsNew';

function Section({ title, desc, children }: { title: string; desc?: string; children: ReactNode }) {
  return (
    <section className="settings-section">
      <div className="settings-intro">
        <h2>{title}</h2>
        {desc && <p>{desc}</p>}
      </div>
      <div className="settings-body">{children}</div>
    </section>
  );
}

const WHILE_PLAYING: { value: string; label: string }[] = [
  { value: 'off', label: 'Off' },
  ...[5, 15, 30, 60].map((m) => ({ value: String(m), label: `Every ${m} minutes` })),
];

const SCHEDULES: { value: string; label: string }[] = [
  { value: 'off', label: 'Off' },
  { value: '1', label: 'Every hour' },
  { value: '6', label: 'Every 6 hours' },
  { value: '24', label: 'Once a day' },
];

export function SettingsScreen() {
  const { api, toast, lib, refresh, scan, navigate, consoleMode } = useApp();
  const [s, setS] = useState<Settings | null>(null);
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [checking, setChecking] = useState(false);

  const [autostart, setAutostart] = useState(false);
  const [removed, setRemoved] = useState<RemovedGame[]>([]);
  const { update, setUpdate } = useApp();
  const [checkingApp, setCheckingApp] = useState(false);
  const [installing, setInstalling] = useState(false);
  const [installProgress, setInstallProgress] = useState<number | null>(null);
  const [flash, showFlash] = useDoneFlash();

  const checkApp = async () => {
    setCheckingApp(true);
    try {
      const u = await api.checkUpdate();
      setUpdate(u);
      if (!u)
        toast({
          tone: 'success',
          title: 'Checkpoint is up to date',
          detail: info ? `Version ${info.version}` : undefined,
        });
    } catch (e) {
      toast({
        tone: 'danger',
        title: 'Could not check for updates',
        detail: errorText(e),
      });
    } finally {
      setCheckingApp(false);
    }
  };
  const install = async () => {
    setInstalling(true);
    setInstallProgress(null);
    const off = api.onUpdateProgress((p) => setInstallProgress(p.total ? p.done / p.total : null));
    try {
      await api.installUpdate();
      showFlash('success');
    } catch (e) {
      showFlash('error');
      toast({
        tone: 'danger',
        title: 'The update was not installed',
        detail: errorText(e),
      });
    } finally {
      off();
      setInstalling(false);
    }
  };

  useEffect(() => {
    api.appInfo().then(setInfo);
    api.listRemoved().then(setRemoved);
    api.getAutostart().then(setAutostart, () => {});
  }, [api]);
  useEffect(() => {
    if (!consoleMode) api.getSettings().then(setS);
  }, [api, consoleMode]);

  const toggleAutostart = async (on: boolean) => {
    try {
      setAutostart(await api.setAutostart(on));
      setS(await api.getSettings());
    } catch (e) {
      toast({ tone: 'danger', title: 'Setting not saved', detail: errorText(e) });
    }
  };

  const bringBack = async (r: RemovedGame) => {
    try {
      await api.restoreRemoved(r.key);
      setRemoved(await api.listRemoved());
      toast({
        tone: 'success',
        title: `${r.title} is back`,
        detail: 'It shows in the library again if it is still on this PC.',
      });
      refresh();
    } catch (e) {
      toast({
        tone: 'danger',
        title: 'Could not bring the game back',
        detail: errorText(e),
      });
    }
  };

  const save = async (next: Settings, message?: string) => {
    const prev = s;
    setS(next);
    try {
      setS(await api.saveSettings(next));
      if (message) toast({ tone: 'success', title: message });
      if (next.vaultDir !== prev?.vaultDir || next.scanRoots !== prev?.scanRoots || next.downloadArt !== prev?.downloadArt) window.setTimeout(refresh, 300);
    } catch (e) {
      setS(prev);
      toast({
        tone: 'danger',
        title: 'Setting not saved',
        detail: errorText(e),
      });
    }
  };

  if (!s) return null;

  const pickVault = async () => {
    const dir = await api.pickFolder('Choose a folder for your backups');
    if (dir) save({ ...s, vaultDir: dir }, 'Backups folder changed');
  };
  const addRoot = async () => {
    const dir = await api.pickFolder('Choose a folder that contains games');
    if (dir && !s.scanRoots.includes(dir)) {
      await save({ ...s, scanRoots: [...s.scanRoots, dir] }, 'Folder added. Scanning…');
      scan();
    }
  };
  const checkManifest = async () => {
    setChecking(true);
    try {
      const n = await api.updateManifest();
      toast({
        tone: 'success',
        title: 'Save database up to date',
        detail: `${n.toLocaleString()} games`,
      });
      setInfo(await api.appInfo());
    } catch (e) {
      toast({
        tone: 'danger',
        title: 'Could not update',
        detail: errorText(e),
      });
    } finally {
      setChecking(false);
    }
  };

  return (
    <div className="settings">
      <header className="page-head">
        <div>
          <h1>Settings</h1>
        </div>
      </header>

      <Section
        title="Move to another PC"
        desc="Put the saves of many games in one backup file, then open it on the other PC (or after reinstalling Windows) to bring them back."
      >
        <div className="button-row">
          <Button icon={<DatabaseBackup size={16} />} onClick={() => navigate('backup')}>
            Make a backup file…
          </Button>
          <Button icon={<FileDown size={16} />} onClick={() => navigate('import')}>
            Open a backup file…
          </Button>
        </div>
      </Section>

      <Section
        title="Backups folder"
        desc="Where Checkpoint keeps every backup of your saves: automatic ones, ones you made, and the ones made before a restore. A second drive or a synced folder keeps them safe if this drive fails."
      >
        <div className="path-row">
          <span className="mono selectable truncate">{lib?.vaultDir ?? s.vaultDir ?? 'Documents\\Checkpoint\\Vault'}</span>
          <Button size="sm" variant="ghost" label="Open folder" icon={<FolderOpen size={14} />} onClick={() => lib && api.openPath(lib.vaultDir)} />
          <Button size="sm" onClick={pickVault}>
            Change…
          </Button>
        </div>
        {s.vaultDir && (
          <button className="link-btn" onClick={() => save({ ...s, vaultDir: null }, 'Using the default backups folder')}>
            Use the default location
          </button>
        )}
        <p className="settings-note">Existing backups stay in the old folder. To bring them along, move everything in it, including the objects folder.</p>
        <Storage />
        <SecondPlace onChange={setS} />
      </Section>

      <Section title="Automatic backups" desc="Checkpoint backs up games whose saves changed. It runs while the app is open or in the tray.">
        <div className="field-row">
          <div className="field">
            <span className="field-label" id="schedule-label">
              Schedule
            </span>
            <Select
              labelId="schedule-label"
              value={s.scheduleHours === null ? 'off' : String(s.scheduleHours)}
              options={SCHEDULES}
              onChange={(v) => save({ ...s, scheduleHours: v === 'off' ? null : Number(v) })}
            />
          </div>
          <div className="field">
            <span className="field-label" id="play-label">
              While you play
            </span>
            <Select
              labelId="play-label"
              disabled={s.scheduleHours === null}
              value={s.scheduleHours === null || s.playBackupMinutes === null ? 'off' : String(s.playBackupMinutes)}
              options={WHILE_PLAYING}
              onChange={(v) => save({ ...s, playBackupMinutes: v === 'off' ? null : Number(v) })}
            />
          </div>
          <label className="field">
            <span className="field-label">Automatic backups kept per save</span>
            <input
              className="input"
              type="number"
              min={1}
              max={100}
              value={s.retention}
              onChange={(e) => setS({ ...s, retention: Number(e.target.value) })}
              onBlur={() =>
                save({
                  ...s,
                  retention: Math.max(1, Math.min(100, s.retention || 1)),
                })
              }
            />
          </label>
        </div>
        <p className="settings-note">
          Beyond these, one a day is kept for the last week. Backups you make yourself, ones kept forever, ones made before a restore and the newest backup of
          each save are never removed automatically.
        </p>
        <Switch
          id="tray"
          checked={s.tray}
          onChange={(v) => save({ ...s, tray: v })}
          label="Keep running in the tray"
          hint="Closing the window hides it, so scheduled backups keep running."
        />
        <Switch
          id="autostart"
          checked={autostart}
          onChange={toggleAutostart}
          label="Start with Windows"
          hint="Checkpoint starts in the tray, so your games are backed up without opening it."
        />
      </Section>

      <Section
        title="Console mode"
        desc="The library full screen, for a controller: browse with the stick, A to open, X to play. Open it with the controller button at the top or F11."
      >
        <Switch
          id="start-console"
          checked={s.startConsole}
          onChange={(v) => save({ ...s, startConsole: v })}
          label="Start in console mode"
          hint="Checkpoint opens straight into console mode. Leave it from its menu or with Esc."
        />
      </Section>

      <Section
        title="Overlay"
        desc="Opens over the game you're playing, in desktop or console mode: back up, stop the game, take a screenshot or start another game."
      >
        <Switch
          id="overlay-enabled"
          checked={s.overlayEnabled}
          onChange={(v) => save({ ...s, overlayEnabled: v })}
          label="Use the overlay"
          hint="Opens over any game. A game in exclusive full screen steps aside and comes back when you close it."
        />
        <Switch
          id="pause-games"
          checked={s.pauseGames}
          onChange={(v) => save({ ...s, pauseGames: v })}
          label="Pause the game behind Checkpoint"
          hint="Freezes your game while the overlay or console mode is open, so it doesn't react to the controller or keyboard. Playing online? Turn it off for that game in its ⋯ menu."
        />
        <div className={`field-row${s.overlayEnabled ? '' : ' is-disabled'}`}>
          <div className="field">
            <span className="field-label">Keyboard shortcut</span>
            <ShortcutField value={s.overlayShortcut} onChange={(v) => save({ ...s, overlayShortcut: v })} disabled={!s.overlayEnabled} />
          </div>
          <div className="field">
            <span className="field-label" id="overlay-pad-label">
              Controller buttons, held together
            </span>
            <Select
              labelId="overlay-pad-label"
              value={s.overlayPad}
              options={PAD_COMBOS.map((c) => ({ value: c, label: padComboLabel(c) }))}
              onChange={(v) => save({ ...s, overlayPad: v })}
            />
          </div>
        </div>
      </Section>

      <Section title="Game folders" desc="Checkpoint checks common game folders on every drive. Add folders where you keep games installed outside a launcher.">
        <div className="roots">
          {s.scanRoots.length === 0 && <span className="faint">No extra folders.</span>}
          {s.scanRoots.map((r) => (
            <div className="path-row" key={r}>
              <span className="mono selectable truncate">{r}</span>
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
        <div className="button-row">
          <Button size="sm" icon={<Plus size={14} />} onClick={addRoot}>
            Add folder…
          </Button>
          {info && (
            <Button size="sm" variant="ghost" icon={<FileText size={14} />} onClick={() => api.openPath(`${info.dataDir}\\scan-report.txt`)}>
              Show scan report
            </Button>
          )}
        </div>
        <p className="settings-note">
          A game counts as installed when its folder has the game's program in it. The scan report lists every folder checked and what was found.
        </p>
      </Section>

      <Section title="Removed games" desc="Games you took out of the library. Their saves and backups were never touched.">
        <div className="roots">
          {removed.length === 0 && <span className="faint">No removed games.</span>}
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
      </Section>

      <Section
        title="Artwork"
        desc="Checkpoint looks for each game's cover and banner online, by its store ID or its name. To use your own image, right-click a game's cover or banner."
      >
        <Switch
          id="art"
          checked={s.downloadArt}
          onChange={(v) => save({ ...s, downloadArt: v })}
          label="Find missing covers and banners online"
          hint="Searches Steam and GOG. Only the game's name or store ID is sent. Games without a cover show their initials."
        />
      </Section>

      <Section
        title="Save database"
        desc="Save locations for known games, from the open Ludusavi project (MIT license), sourced from PCGamingWiki. Checkpoint updates it every time it starts."
      >
        {info && (
          <dl className="facts facts-inline">
            <div>
              <dt>Games</dt>
              <dd>{info.manifestGames.toLocaleString()}</dd>
            </div>
            <div>
              <dt>Source</dt>
              <dd>{info.manifestSource === 'updated' ? 'Downloaded update' : 'Included with the app'}</dd>
            </div>
            <div>
              <dt>Last checked</dt>
              <dd>{formatRelative(info.manifestChecked)}</dd>
            </div>
          </dl>
        )}
        <Button size="sm" icon={<RefreshCw size={14} className={checking ? 'spin' : ''} />} onClick={checkManifest} disabled={checking}>
          {checking ? 'Checking…' : 'Check for database updates'}
        </Button>
      </Section>

      <Section title="Activity" desc="Everything Checkpoint did: backups, restores, and any problems with what to do about them.">
        <Button size="sm" icon={<ScrollText size={14} />} onClick={() => navigate('activity')}>
          Open activity
        </Button>
      </Section>

      <Section title="About">
        <dl className="facts facts-inline">
          <div>
            <dt>Version</dt>
            <dd>{info?.version ?? '…'}</dd>
          </div>
          <div>
            <dt>This PC</dt>
            <dd className="truncate">{info?.machine ?? '…'}</dd>
          </div>
          <div className="facts-action">
            <dt className="sr-only">Updates</dt>
            <dd>
              <Button size="sm" icon={<RefreshCw size={14} className={checkingApp ? 'spin' : ''} />} onClick={checkApp} disabled={checkingApp || installing}>
                {checkingApp ? 'Checking…' : 'Check for updates'}
              </Button>
            </dd>
          </div>
        </dl>
        <AnimatePresence initial={false}>
          {update && (
            <motion.div
              className="update-row"
              initial={{ opacity: 0, height: 0 }}
              animate={{
                opacity: 1,
                height: 'auto',
                transition: { duration: dur.slow, ease },
              }}
              exit={{
                opacity: 0,
                height: 0,
                transition: { duration: dur.fast },
              }}
            >
              <div className="update-row-inner">
                <div className="update-text">
                  <span className="update-badge">
                    <UpdateDot />v{update.version}
                  </span>
                  <strong>Version {update.version} is ready</strong>
                  {update.portable && <span className="faint">This copy is portable. Download the new version and replace this file.</span>}
                  {update.notes && <span className="faint">{update.notes}</span>}
                </div>
                {update.portable ? (
                  <Button variant="primary" icon={<Download size={16} />} onClick={() => api.openReleasesPage()}>
                    Download
                  </Button>
                ) : (
                  <ProgressButton
                    phase={installing ? 'running' : (flash ?? 'idle')}
                    progress={installProgress}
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
        <Switch
          id="auto-update"
          checked={s.autoUpdateCheck}
          onChange={(v) => save({ ...s, autoUpdateCheck: v })}
          label="Check for updates automatically"
          hint="When Checkpoint starts and once a day. You choose when to install."
        />
        {info && (
          <div className="path-row">
            <span className="mono faint truncate">{info.dataDir}</span>
            <Button size="sm" variant="ghost" label="Open app data folder" icon={<FolderOpen size={14} />} onClick={() => api.openPath(info.dataDir)} />
          </div>
        )}
        <div>
          <Button size="sm" icon={<Sparkles size={14} />} onClick={showWhatsNew}>
            About this update
          </Button>
        </div>
        {info?.canUninstall && (
          <button
            className="link-btn"
            onClick={() => api.openUninstaller().catch((e) => toast({ tone: 'danger', title: "Couldn't open the uninstaller", detail: errorText(e) }))}
          >
            Uninstall Checkpoint…
          </button>
        )}
      </Section>
    </div>
  );
}
