import { useState } from 'react';
import { DatabaseBackup, FileDown, FolderOpen } from 'lucide-react';
import { useApp, useProgress } from '../../app/store';
import { Button } from '../../components/Button';
import { ProgressBar } from '../../components/ProgressBar';
import { Select } from '../../components/Select';
import { errorText } from '../../lib/errors';
import { formatBytes, plural } from '../../lib/format';
import { SecondPlace } from './SecondPlace';
import { Section, type SettingsProps } from './Section';
import { Storage } from './Storage';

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
const KEEP: { value: string; label: string }[] = [3, 5, 10, 20, 50, 100].map((n) => ({ value: String(n), label: String(n) }));
const orNull = (v: string) => (v === 'off' ? null : Number(v));

/** When backups are made, where they are kept and how much space they take. */
export function BackupSettings({ s, save, setS }: SettingsProps) {
  const { navigate } = useApp();
  const keep = KEEP.some((k) => k.value === String(s.retention)) ? KEEP : [...KEEP, { value: String(s.retention), label: String(s.retention) }];
  return (
    <>
      <Section title="Automatic backups" desc="Games are backed up when you stop playing. These back up what changed in between.">
        <div className="field-row">
          <div className="field">
            <span className="field-label" id="schedule-label">
              Back up changed games
            </span>
            <Select
              labelId="schedule-label"
              value={s.scheduleHours === null ? 'off' : String(s.scheduleHours)}
              options={SCHEDULES}
              onChange={(v) => save({ ...s, scheduleHours: orNull(v) })}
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
              onChange={(v) => save({ ...s, playBackupMinutes: orNull(v) })}
            />
          </div>
          <div className="field">
            <span className="field-label" id="keep-label">
              Automatic backups kept per save
            </span>
            <Select labelId="keep-label" value={String(s.retention)} options={keep} onChange={(v) => save({ ...s, retention: Number(v) })} />
          </div>
        </div>
        <p className="settings-note">
          One a day is also kept for the last week. Backups you make yourself, ones kept forever and the newest of each save are never removed automatically.
        </p>
      </Section>

      <Section title="Backups folder" desc="Files that didn't change between backups are kept once, so a new backup only takes the space of what changed.">
        <Folder s={s} setS={setS} />
        <Storage />
      </Section>

      <Section title="Second place" desc="Every backup is also copied here. Pick another drive or a synced folder, so a broken drive doesn't take your backups with it.">
        <SecondPlace onChange={setS} />
      </Section>

      <Section title="Move to another PC" desc="Put the saves of many games in one backup file, then open it on the other PC, or after reinstalling Windows.">
        <div className="button-row">
          <Button icon={<DatabaseBackup size={16} />} onClick={() => navigate('backup')}>
            Make a backup file…
          </Button>
          <Button variant="ghost" icon={<FileDown size={16} />} onClick={() => navigate('import')}>
            Open a backup file…
          </Button>
        </div>
      </Section>
    </>
  );
}

/** Where the backups are, and moving them somewhere else. */
function Folder({ s, setS }: Pick<SettingsProps, 's' | 'setS'>) {
  const { api, lib, confirm, toast, refresh } = useApp();
  const progress = useProgress();
  const [moving, setMoving] = useState(false);

  const move = async (dir: string | null) => {
    const size = lib?.vaultBytes ? ` (${formatBytes(lib.vaultBytes)})` : '';
    const ok = await confirm({
      title: 'Move your backups?',
      body: (
        <>
          Checkpoint copies every backup{size} to {dir ? <strong>{dir}</strong> : 'the default folder'} and uses them there from then on. The old folder stays
          until you delete it yourself.
        </>
      ),
      confirmLabel: 'Move backups',
    });
    if (!ok) return;
    setMoving(true);
    try {
      const m = await api.moveBackups(dir);
      setS(m.settings);
      await refresh();
      toast({
        tone: m.failed ? 'info' : 'success',
        title: 'Backups folder changed',
        detail: m.failed ? `${plural(m.failed, 'damaged backup')} stayed in the old folder.` : 'Your backups are in the new folder. You can delete the old one.',
        action: { label: 'Open old folder', run: () => api.openPath(m.oldDir) },
      });
    } catch (e) {
      toast({ tone: 'danger', title: 'Backups folder not changed', detail: errorText(e) });
    } finally {
      setMoving(false);
    }
  };
  const pick = async () => {
    const dir = await api.pickFolder('Choose a folder for your backups');
    if (dir) move(dir);
  };

  if (moving) {
    const at = progress?.op === 'move' ? progress : null;
    return (
      <div className="work" role="status">
        <span>Copying your backups{at ? `, ${at.done} of ${at.total}` : ''}…</span>
        <ProgressBar value={at ? at.done / Math.max(1, at.total) : null} label="Copying your backups" />
      </div>
    );
  }
  return (
    <>
      <div className="path-row">
        <span className="path selectable truncate">{lib?.vaultDir ?? s.vaultDir}</span>
        <Button size="sm" variant="ghost" label="Open folder" icon={<FolderOpen size={14} />} onClick={() => lib && api.openPath(lib.vaultDir)} />
        <Button size="sm" variant="ghost" onClick={pick}>
          Move…
        </Button>
      </div>
      {s.vaultDir && (
        <button className="link-btn" onClick={() => move(null)}>
          Move back to the default folder
        </button>
      )}
    </>
  );
}
