import { useEffect, useRef, useState } from 'react';
import { Check, Pencil, Pin, PinOff, RotateCcw, Share, Trash2 } from 'lucide-react';
import { useApp } from '../../app/store';
import type { BackupEntry } from '../../api';
import { formatBytes, formatDateTime, formatRelative, plural } from '../../lib/format';
import { Button } from '../../components/Button';
import { errorText } from '../../lib/errors';

const KIND: Record<BackupEntry['kind'], string | null> = {
  manual: null,
  scheduled: 'Automatic',
  safety: 'Before restore',
  imported: 'Imported',
};

export function BackupRow({ entry, latest }: { entry: BackupEntry; latest?: boolean }) {
  const { api, toast, confirm, openRestore, refresh } = useApp();
  const [editing, setEditing] = useState(false);
  const [label, setLabel] = useState(entry.label ?? '');
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => setLabel(entry.label ?? ''), [entry.label]);
  useEffect(() => {
    if (editing) input.current?.select();
  }, [editing]);

  const protectedUntil = entry.pinnedUntil && new Date(entry.pinnedUntil) > new Date();
  const kind = entry.whilePlaying ? 'While playing' : KIND[entry.kind];

  const saveLabel = async () => {
    setEditing(false);
    if ((entry.label ?? '') === label.trim()) return;
    try {
      await api.setBackupLabel(entry.id, label.trim() || null);
    } catch (e) {
      toast({ tone: 'danger', title: 'Could not rename backup', detail: errorText(e) });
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

  return (
    <div className={`backup-row${latest ? ' is-latest' : ''}`}>
      <div className="backup-main">
        <div className="backup-when">
          <span title={formatDateTime(entry.created)}>{formatRelative(entry.created)}</span>
          <span className="backup-date tabular faint">{formatDateTime(entry.created)}</span>
        </div>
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
              placeholder="Add a label, e.g. Before final boss"
              onChange={(e) => setLabel(e.target.value)}
              onBlur={saveLabel}
              onKeyDown={(e) => {
                if (e.key === 'Escape') {
                  e.stopPropagation();
                  setLabel(entry.label ?? '');
                  setEditing(false);
                }
              }}
            />
            <Button size="sm" variant="ghost" label="Save label" icon={<Check size={14} />} type="submit" />
          </form>
        ) : (
          <button className="backup-label" onClick={() => setEditing(true)} title="Rename">
            {entry.label ? <span>{entry.label}</span> : <span className="faint">Add label</span>}
            <Pencil size={12} />
          </button>
        )}
      </div>
      <div className="backup-meta">
        {(entry.pinned || protectedUntil) && (
          <span className="tag" title={entry.pinned ? 'Kept forever: never removed automatically' : 'Kept for 30 days'}>
            <Pin size={11} />
            {entry.pinned ? 'Kept forever' : 'Kept 30 days'}
          </span>
        )}
        {kind && <span className={`tag${entry.kind === 'safety' ? ' tag-info' : ''}`}>{kind}</span>}
        <span className="tabular faint backup-size">{formatBytes(entry.size)}</span>
      </div>
      <div className="backup-actions">
        <Button
          size="sm"
          variant="ghost"
          icon={<RotateCcw size={14} />}
          onClick={() => openRestore({ archive: entry.path, mode: 'vault', gameKey: entry.gameKey })}
        >
          Restore
        </Button>
        <Button
          size="sm"
          variant="ghost"
          label={entry.pinned ? 'Stop keeping forever' : 'Keep forever'}
          icon={entry.pinned ? <PinOff size={14} /> : <Pin size={14} />}
          onClick={() => api.setBackupPinned(entry.id, !entry.pinned)}
        />
        <Button size="sm" variant="ghost" label="Save as a file" icon={<Share size={14} />} onClick={doExport} />
        <Button size="sm" variant="ghost" label="Delete" icon={<Trash2 size={14} />} onClick={doDelete} className="danger-hover" />
      </div>
    </div>
  );
}
