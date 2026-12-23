import { useEffect, useRef, useState } from 'react';
import { Pencil, Pin, PinOff, RotateCcw, Share, Trash2 } from 'lucide-react';
import { useApp, type RestoreRequest } from '../../app/store';
import type { BackupEntry } from '../../api';
import { capital, formatBytes, formatDateTime, formatRelative, plural } from '../../lib/format';
import { Button } from '../../components/Button';
import { MoreMenu } from '../../components/MoreMenu';
import type { PopupItem } from '../../components/PopupMenu';
import { backupKind } from '../../lib/saves';
import { errorText } from '../../lib/errors';

interface Props {
  entry: BackupEntry;
  /** The save it is of, when another one is being played. */
  from?: RestoreRequest['from'];
  /** Why it can't be restored now. */
  blocked?: string;
}

/** One backup in a save's list. */
export function BackupRow({ entry, from, blocked }: Props) {
  const { api, toast, confirm, openRestore, refresh } = useApp();
  const [editing, setEditing] = useState(false);
  const [label, setLabel] = useState(entry.label ?? '');
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => setLabel(entry.label ?? ''), [entry.label]);
  useEffect(() => {
    if (editing) input.current?.select();
  }, [editing]);

  const protectedUntil = entry.pinnedUntil && new Date(entry.pinnedUntil) > new Date();

  const saveLabel = async () => {
    setEditing(false);
    if ((entry.label ?? '') === label.trim()) return;
    try {
      await api.setBackupLabel(entry.id, label.trim() || null);
    } catch (e) {
      toast({ tone: 'danger', title: 'Could not rename backup', detail: errorText(e) });
    }
  };

  const togglePinned = async () => {
    try {
      await api.setBackupPinned(entry.id, !entry.pinned);
    } catch (e) {
      toast({ tone: 'danger', title: "Couldn't change the backup", detail: errorText(e) });
    }
  };

  const doExport = async () => {
    const name = `${entry.title.replace(/[^\w\- ]+/g, '').trim()} ${entry.created.slice(0, 10)}.checkpoint`;
    const dest = await api.pickSaveLocation(name);
    if (!dest) return;
    try {
      const out = await api.exportBackup(entry.id, dest);
      toast({ tone: 'success', title: 'Backup saved as a file', detail: out });
    } catch (e) {
      toast({ tone: 'danger', title: 'Export failed', detail: errorText(e) });
    }
  };

  const doDelete = async () => {
    const ok = await confirm({
      title: 'Delete this backup?',
      body: (
        <>
          The {formatDateTime(entry.created)} backup of <strong>{entry.title}</strong> ({plural(entry.fileCount, 'file')}, {formatBytes(entry.size)}) will be
          permanently deleted. Your current saves are not affected.
        </>
      ),
      confirmLabel: 'Delete backup',
      danger: true,
    });
    if (!ok) return;
    try {
      await api.deleteBackup(entry.id);
      toast({ tone: 'success', title: 'Backup deleted' });
      refresh();
    } catch (e) {
      toast({ tone: 'danger', title: 'Could not delete backup', detail: errorText(e) });
    }
  };

  const menu: PopupItem[] = [
    { label: entry.label ? 'Rename' : 'Add a label', icon: <Pencil size={15} />, run: () => setEditing(true) },
    {
      label: entry.pinned ? 'Stop keeping forever' : 'Keep forever',
      icon: entry.pinned ? <PinOff size={15} /> : <Pin size={15} />,
      run: togglePinned,
    },
    { label: 'Save as a file…', icon: <Share size={15} />, run: doExport },
    { label: 'Delete…', icon: <Trash2 size={15} />, run: doDelete },
  ];
  const kept = entry.pinned ? 'Kept forever' : protectedUntil ? 'Kept for 30 days' : null;

  return (
    <div className="backup-row">
      <div className="backup-main">
        {editing ? (
          <form
            className="backup-label-edit"
            onSubmit={(e) => {
              e.preventDefault();
              saveLabel();
            }}
          >
            <input
              ref={input}
              className="input input-sm"
              value={label}
              maxLength={80}
              aria-label="Label"
              placeholder="Before the final boss"
              onChange={(e) => setLabel(e.target.value)}
              onBlur={saveLabel}
              onKeyDown={(e) => {
                if (e.key !== 'Escape') return;
                e.stopPropagation();
                setLabel(entry.label ?? '');
                setEditing(false);
              }}
            />
          </form>
        ) : (
          <div className="backup-name truncate">{entry.label ?? capital(formatRelative(entry.created))}</div>
        )}
        <div className="backup-meta">
          {[formatDateTime(entry.created), formatBytes(entry.size), backupKind(entry), kept].filter(Boolean).map((part) => (
            <span key={part}>{part}</span>
          ))}
        </div>
      </div>
      <div className="backup-actions">
        <Button
          size="sm"
          variant="ghost"
          icon={<RotateCcw size={14} />}
          disabled={!!blocked}
          title={blocked}
          onClick={() => openRestore({ archive: entry.path, mode: 'vault', gameKey: entry.gameKey, from })}
        >
          Restore
        </Button>
        <MoreMenu size="sm" items={menu} label={`More actions for the backup of ${formatDateTime(entry.created)}`} />
      </div>
    </div>
  );
}
