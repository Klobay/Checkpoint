import { useEffect, useMemo, useState } from 'react';
import { AnimatePresence } from 'motion/react';
import { Pin, PinOff, Undo2 } from 'lucide-react';
import type { BackupEntry, RestorePlan } from '../../api';
import { useApp } from '../../app/store';
import { errorText } from '../../lib/errors';
import { capital, formatBytes, formatDateTime, formatRelative, plural } from '../../lib/format';
import { planSummary } from '../../lib/restorePlan';
import { backupKind } from '../../lib/saves';
import { useBackups } from '../backups/useBackups';
import { useSaves } from '../saves/useSaves';
import { Hints } from './Hints';
import { Sheet, type SheetItem } from './Sheet';
import { useConsole } from './consoleContext';
import { useButtons } from './useButtons';

/** A game's earlier backups, by save: restore one, or keep it for good. */
export function BackupsScreen({ gameKey, slot }: { gameKey: string; slot?: string }) {
  const { lib } = useApp();
  const { fx, back, openMenu } = useConsole();
  const game = lib?.games.find((g) => g.key === gameKey);
  const { list, error } = useBackups(gameKey);
  const { saves } = useSaves(gameKey);
  const [picked, setPicked] = useState<string | null>(null);
  const entry = list?.find((b) => b.id === picked) ?? null;
  const nav = useButtons<HTMLElement>({ name: `backups:${gameKey}`, active: entry === null, on: { b: back, menu: openMenu } });

  // The save being played first, then the others; only one save when asked for.
  const groups = useMemo(() => {
    const all = [...(saves ?? [])].sort((a, b) => Number(b.active) - Number(a.active));
    return all
      .filter((s) => !slot || s.id === slot)
      .map((s) => ({ save: s, backups: (list ?? []).filter((b) => b.slot === s.id) }))
      .filter((g) => g.backups.length > 0);
  }, [saves, list, slot]);
  if (!game) return null;

  return (
    <>
      <section className="console-scroll console-page is-narrow" data-scroll {...nav}>
        <h1 className="console-page-title">Backups of {game.title}</h1>
        {error && <p className="console-text">{error}</p>}
        {list && saves && groups.length === 0 && !error && <p className="console-text">There are no backups here yet.</p>}
        {groups.map(({ save, backups }) => (
          <div key={save.id} className="console-list">
            <h2 className="console-heading">
              {save.name} <span>{save.active ? 'Playing now' : plural(backups.length, 'backup')}</span>
            </h2>
            {backups.map((b) => (
              <button key={b.id} className="console-item" data-nav data-id={b.id} tabIndex={-1} onClick={() => (fx('select'), setPicked(b.id))}>
                <span className="console-item-text">
                  {b.label ?? capital(formatRelative(b.created))}
                  <small>{[formatDateTime(b.created), formatBytes(b.size), backupKind(b)].filter(Boolean).join(' · ')}</small>
                </span>
                {b.pinned && <Pin aria-label="Kept forever" />}
              </button>
            ))}
          </div>
        ))}
      </section>
      <Hints
        hints={[
          { action: 'a', label: 'Select' },
          { action: 'b', label: 'Back', run: back },
          { action: 'menu', label: 'Menu', run: openMenu },
        ]}
      />
      <AnimatePresence>
        {entry && (
          <BackupSheet
            key={entry.id}
            entry={entry}
            save={saves?.find((s) => s.id === entry.slot)?.name ?? null}
            playing={game.activeSave}
            running={game.running}
            onClose={() => setPicked(null)}
          />
        )}
      </AnimatePresence>
    </>
  );
}

interface SheetProps {
  entry: BackupEntry;
  /** The save this backup belongs to, and the one being played, where it is restored to. */
  save: string | null;
  playing: string;
  running: boolean;
  onClose(): void;
}

/** One backup: what restoring it would change, then restoring it. */
function BackupSheet({ entry, save, playing, running, onClose }: SheetProps) {
  const { api, toast, refresh } = useApp();
  const { fx } = useConsole();
  const [plan, setPlan] = useState<RestorePlan | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [working, setWorking] = useState(false);
  useEffect(() => {
    let live = true;
    api.planRestore(entry.path, entry.gameKey, {}).then(
      (p) => live && setPlan(p),
      (e) => live && setProblem(errorText(e)),
    );
    return () => {
      live = false;
    };
  }, [api, entry.path, entry.gameKey]);
  const summary = plan && planSummary(plan);

  const restore = async () => {
    if (working) return;
    if (!plan) return fx('edge');
    fx('select');
    setWorking(true);
    try {
      const out = await api.applyRestore(plan, true);
      const undo = async () => {
        try {
          await api.undoRestore(out);
          toast({ tone: 'success', title: 'Restore undone', detail: 'Your previous saves are back.' });
          refresh();
        } catch (e) {
          fx('error');
          toast({ tone: 'danger', title: "Couldn't undo the restore", detail: errorText(e) });
        }
      };
      const canUndo = out.safetyBackup !== null || out.created.length > 0;
      const action = canUndo && !out.putBack ? { label: 'Undo', run: undo } : undefined;
      if (out.failed) {
        fx('error');
        toast({
          tone: 'danger',
          title: out.putBack ? 'Not restored. Your files are as they were.' : 'The restore stopped halfway',
          detail: out.failed,
          action,
        });
      } else {
        fx('switch');
        toast({ tone: 'success', title: `${entry.title} restored`, detail: `Back to ${formatDateTime(entry.created)}.`, action });
      }
      await refresh();
      onClose();
    } catch (e) {
      fx('error');
      setProblem(errorText(e));
    } finally {
      setWorking(false);
    }
  };
  const keep = () => {
    fx('toggle');
    api.setBackupPinned(entry.id, !entry.pinned).catch((e) => {
      fx('error');
      toast({ tone: 'danger', title: "Couldn't change the backup", detail: errorText(e) });
    });
  };

  const items: SheetItem[] = working
    ? []
    : [
        ...(summary?.possible !== false && !running && !problem ? [{ label: 'Restore this backup', icon: Undo2, first: true, run: restore }] : []),
        { label: entry.pinned ? 'Stop keeping it forever' : 'Keep it forever', icon: entry.pinned ? PinOff : Pin, run: keep },
      ];
  return (
    <Sheet title={entry.label ?? formatDateTime(entry.created)} items={items} locked={working} onClose={() => (fx('back'), onClose())}>
      {working ? (
        <>
          <p>Restoring. Keep the PC on.</p>
          <span className="console-loading" aria-hidden="true">
            <i />
          </span>
        </>
      ) : (
        <>
          <p className="console-dim">
            {plural(entry.fileCount, 'file')}, {formatBytes(entry.size)}, made on {entry.machine}
          </p>
          {problem ? (
            <p>{problem}</p>
          ) : running ? (
            <p>Stop the game to restore a backup.</p>
          ) : summary ? (
            <>
              <p>{summary.change}</p>
              {summary.warning && <p className="console-warning">{summary.warning}</p>}
              {summary.possible && save && save !== playing && (
                <p className="console-warning">
                  This backup is from {save}. It goes into {playing}, the save you're playing. To play {save}, switch to it instead.
                </p>
              )}
            </>
          ) : (
            <p>Checking what would change.</p>
          )}
        </>
      )}
    </Sheet>
  );
}
