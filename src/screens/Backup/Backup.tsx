import { useEffect, useMemo, useRef, useState } from 'react';
import { BackToSettings } from '../Settings/BackToSettings';
import { AnimatePresence, motion } from 'motion/react';
import { AlertTriangle, CheckCircle2, ChevronRight, DatabaseBackup, FolderOpen, Search, X } from 'lucide-react';
import { CountUp } from '../../components/CountUp';
import { useApp, useProgress } from '../../app/store';
import type { AppBackupInfo, GameView } from '../../api';
import { Button } from '../../components/Button';
import { Cover } from '../../components/Cover';
import { ProgressButton, useDoneFlash } from '../../components/ProgressButton';
import { Switch } from '../../components/Switch';
import { formatBytes, formatRelative, plural, statusLine, storeName } from '../../lib/format';
import { filterGames, hasLauncher, type Launcher, launcherCounts } from '../../lib/library';
import { canBackUp, initialSelection, needsBackup, selectionState, summarize, toggleShown } from '../../lib/backupSelection';
import { errorText } from '../../lib/errors';
import { dur, ease } from '../../lib/motion';
import { clearBackupResult, startBackupRun, useBackupRun } from '../../features/backupRun/run';

const SETTINGS_KEY = 'checkpoint.backup.includeSettings';

/** Why a game can't be ticked. */
function blockedReason(g: GameView): string {
  if (g.status === 'needsReview') return 'Pick which save it is first';
  if (g.status === 'restorable') return 'No saves on this PC';
  return 'No saves found';
}

/** Back up a chosen set of games, plus Checkpoint's own settings. */
export function Backup() {
  const { lib, api, openGame, refresh, toast, confirm } = useApp();
  const progress = useProgress();
  const [flash, showFlash] = useDoneFlash();
  const run = useBackupRun();
  const games = useMemo(() => lib?.games ?? [], [lib]);

  const [launcher, setLauncher] = useState<Launcher>('all');
  const [query, setQuery] = useState('');
  const [onlyNeeded, setOnlyNeeded] = useState(false);
  const [selected, setSelected] = useState<Set<string>>(() => initialSelection(games));
  const [includeSettings, setIncludeSettings] = useState(() => localStorage.getItem(SETTINGS_KEY) !== 'false');
  const [saved, setSaved] = useState<AppBackupInfo[] | null>(null);
  const [showSaved, setShowSaved] = useState(false);
  const [restoring, setRestoring] = useState<string | null>(null);
  const [dest, setDest] = useState<string | null>(null);
  const mounted = useRef(true);
  const inited = useRef(games.length > 0);
  const selectAll = useRef<HTMLInputElement>(null);

  // Where the backup file goes: the last folder used, with today's date in the name.
  useEffect(() => {
    api
      .defaultBackupFile()
      .then(setDest)
      .catch(() => setDest(null));
  }, [api, run.result]);
  const changeDest = async () => {
    const p = await api.pickSaveLocation(dest ?? 'Checkpoint backup.checkpoint', 'Save the backup file');
    if (p) setDest(p.toLowerCase().endsWith('.checkpoint') ? p : `${p}.checkpoint`);
  };

  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);

  // The library may arrive after the page opens: start from the games that need a backup.
  useEffect(() => {
    if (!inited.current && games.length) {
      inited.current = true;
      setSelected(initialSelection(games));
    }
  }, [games]);

  // A launcher with no games left falls back to every game.
  useEffect(() => {
    if (!hasLauncher(games, launcher)) setLauncher('all');
  }, [games, launcher]);

  const loadSaved = useMemo(
    () => () =>
      api
        .listAppBackups()
        .then(setSaved)
        .catch(() => setSaved([])),
    [api],
  );
  useEffect(() => {
    loadSaved();
  }, [loadSaved, run.result]);

  const shown = useMemo(() => {
    const list = filterGames(games, launcher, query);
    return onlyNeeded ? list.filter(needsBackup) : list;
  }, [games, launcher, query, onlyNeeded]);
  const pickable = shown.filter(canBackUp);
  const allState = selectionState(selected, shown);
  const summary = useMemo(() => summarize(games, selected), [games, selected]);
  const neededCount = games.filter(needsBackup).length;

  useEffect(() => {
    if (selectAll.current) selectAll.current.indeterminate = allState === 'some';
  }, [allState]);

  const toggle = (key: string) =>
    setSelected((s) => {
      const out = new Set(s);
      if (out.has(key)) out.delete(key);
      else out.add(key);
      return out;
    });

  const setSettings = (v: boolean) => {
    setIncludeSettings(v);
    localStorage.setItem(SETTINGS_KEY, String(v));
  };

  const start = async () => {
    const result = await startBackupRun(api, summary.keys, includeSettings, dest);
    await refresh();
    if (!result) return;
    const done = new Set(result.backedUp.map((b) => b.gameKey));
    if (mounted.current) {
      showFlash(result.failed.length || result.settingsError || result.fileError ? 'error' : 'success');
      setSelected((s) => new Set([...s].filter((k) => !done.has(k))));
    } else {
      // The page was left while it ran: say how it went.
      const bad = result.failed.length + (result.settingsError ? 1 : 0) + (result.fileError ? 1 : 0);
      toast({
        tone: bad ? 'danger' : 'success',
        title: bad ? `Backup finished with ${plural(bad, 'problem')}` : 'Backup finished',
        detail: result.file ? `Saved to ${result.file}` : `${plural(result.backedUp.length, 'game')} backed up. Open Backup for details.`,
      });
    }
  };

  const restoreSettings = async (b: AppBackupInfo) => {
    const ok = await confirm({
      title: 'Restore Checkpoint settings?',
      body: (
        <>
          Settings and the games you added by hand go back to how they were {formatRelative(b.created)} on <strong>{b.machine}</strong>. The backups folder
          stays where it is. Playtime, favorites and games you added since are kept.
        </>
      ),
      confirmLabel: 'Restore settings',
    });
    if (!ok) return;
    setRestoring(b.path);
    try {
      await api.restoreAppBackup(b.path);
      await refresh();
      toast({
        tone: 'success',
        title: 'Settings restored',
        detail: 'Checkpoint scanned your games again with them.',
      });
    } catch (e) {
      toast({
        tone: 'danger',
        title: "Couldn't restore settings",
        detail: errorText(e),
      });
    } finally {
      setRestoring(null);
    }
  };

  const count = summary.keys.length;
  // Whole-run progress: games finished, plus how far the current game's files are.
  const fileShare = run.step && progress?.op === 'backup' && progress.label === run.step.title ? progress.done / Math.max(1, progress.total) : 0;
  const overall = run.step ? (run.step.index - 1 + Math.min(1, fileShare)) / run.step.total : null;
  const nothing = count === 0 && !includeSettings;
  const action = count ? `Back up ${plural(count, 'game')}` : 'Back up settings';
  const latest = saved?.[0];

  return (
    <div className="backup-page">
      <BackToSettings />
      <header className="page-head">
        <div>
          <h1>Make a backup file</h1>
          <div className="page-sub">
            {lib
              ? neededCount
                ? `${plural(neededCount, 'game')} changed since the last backup. Each game you pick is backed up and goes into the backup file.`
                : 'Every game is backed up. Pick any to back it up again.'
              : 'Loading your library…'}
          </div>
        </div>
        <div className="page-actions">
          <label className="search">
            <Search size={15} />
            <input
              className="search-input"
              placeholder="Search games"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              onKeyDown={(e) => e.key === 'Escape' && setQuery('')}
              aria-label="Search games"
            />
            {query && (
              <button className="search-clear" onClick={() => setQuery('')} aria-label="Clear search">
                <X size={14} />
              </button>
            )}
          </label>
        </div>
      </header>

      <section className="pick-settings" aria-label="Checkpoint settings">
        <Switch
          id="include-settings"
          checked={includeSettings}
          onChange={setSettings}
          disabled={run.running}
          label="Include Checkpoint settings"
          hint="Your settings, playtime, favorites and the games you added by hand, saved in the backup file and in the backups folder."
        />
        <div className="pick-settings-foot">
          <span className="faint">{latest ? `Last saved ${formatRelative(latest.created)} on ${latest.machine}` : saved ? 'Not saved yet' : ''}</span>
          {latest && (
            <button className="link-btn pick-saved-toggle" aria-expanded={showSaved} onClick={() => setShowSaved((v) => !v)}>
              Restore…
              <ChevronRight size={14} className={showSaved ? 'is-open' : ''} />
            </button>
          )}
        </div>
        <AnimatePresence initial={false}>
          {showSaved && saved && saved.length > 0 && (
            <motion.ul
              className="pick-saved"
              initial={{ height: 0, opacity: 0 }}
              animate={{ height: 'auto', opacity: 1 }}
              exit={{ height: 0, opacity: 0 }}
              transition={{ duration: dur.med, ease }}
            >
              {saved.map((b) => (
                <li key={b.path}>
                  <span>
                    {new Date(b.created).toLocaleString(undefined, {
                      dateStyle: 'medium',
                      timeStyle: 'short',
                    })}
                    <span className="faint">
                      {' '}
                      · {b.machine} · {plural(b.customCount, 'added game')}
                    </span>
                  </span>
                  <Button size="sm" variant="ghost" loading={restoring === b.path} disabled={!!restoring || run.running} onClick={() => restoreSettings(b)}>
                    Restore
                  </Button>
                </li>
              ))}
            </motion.ul>
          )}
        </AnimatePresence>
      </section>

      {games.length > 0 && (
        <div className="launcher-tags" role="group" aria-label="Launchers">
          {launcherCounts(games).map((l) => (
            <button
              key={l.value}
              className={`launcher-tag${launcher === l.value ? ' is-active' : ''}`}
              aria-pressed={launcher === l.value}
              onClick={() => setLauncher(l.value)}
            >
              {l.label}
              <span className="launcher-tag-count">{l.count}</span>
            </button>
          ))}
        </div>
      )}

      <div className="pick-toolbar">
        <label className={`pick-all${pickable.length ? '' : ' is-disabled'}`}>
          <input
            ref={selectAll}
            type="checkbox"
            className="check"
            checked={allState === 'all'}
            disabled={!pickable.length || run.running}
            onChange={() => setSelected((s) => toggleShown(s, shown))}
          />
          <span>{launcher === 'all' && !query && !onlyNeeded ? 'Select all games' : `Select all ${plural(pickable.length, 'game')} shown`}</span>
        </label>
        <button className={`launcher-tag pick-filter${onlyNeeded ? ' is-active' : ''}`} aria-pressed={onlyNeeded} onClick={() => setOnlyNeeded((v) => !v)}>
          Needs a backup only
          <span className="launcher-tag-count">{neededCount}</span>
        </button>
        <span className="pick-count faint">
          {count ? (
            <>
              <CountUp value={count} /> selected
            </>
          ) : (
            'None selected'
          )}
        </span>
      </div>

      <div className="pick-list" role="group" aria-label="Games to back up">
        {!lib &&
          Array.from({ length: 6 }, (_, i) => (
            <div key={i} className="pick-row pick-skeleton" aria-hidden="true">
              <span className="skeleton-line" style={{ width: 18, height: 18, animationDelay: `${i * 60}ms` }} />
              <span className="skeleton-line" style={{ width: 36, height: 48, animationDelay: `${i * 60}ms` }} />
              <span className="skeleton-line" style={{ width: `${40 + ((i * 17) % 30)}%`, animationDelay: `${i * 60}ms` }} />
            </div>
          ))}
        {shown.map((g) => {
          const ok = canBackUp(g);
          const on = ok && selected.has(g.key);
          return (
            <label key={g.key} className={`pick-row${on ? ' is-on' : ''}${ok ? '' : ' is-disabled'}`}>
              <input type="checkbox" className="check" checked={on} disabled={!ok || run.running} onChange={() => toggle(g.key)} />
              <Cover game={g} className="pick-cover" />
              <span className="pick-main">
                <span className="pick-title truncate">{g.title}</span>
                <span className="pick-sub truncate">
                  {storeName(g.store)} · {ok ? statusLine(g) : blockedReason(g)}
                </span>
              </span>
              {g.status === 'needsReview' ? (
                <button
                  className="link-btn"
                  onClick={(e) => {
                    e.preventDefault();
                    openGame(g.key);
                  }}
                >
                  Open
                </button>
              ) : (
                <span className="pick-size">{ok ? formatBytes(g.size) : ''}</span>
              )}
            </label>
          );
        })}
        {lib && shown.length === 0 && <div className="pick-empty faint">{onlyNeeded ? 'Nothing here needs a backup.' : 'No games match.'}</div>}
      </div>

      <div className="backup-spacer" />
      <div className="backup-dock">
        <AnimatePresence>
          {(run.result || run.error) && !run.running && (
            <motion.div
              className="pick-result"
              role="status"
              initial={{ opacity: 0, y: 6 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: 6 }}
              transition={{ duration: dur.med, ease }}
            >
              {run.error ? (
                <div className="callout callout-danger">
                  <span>
                    <strong>The backup stopped.</strong> {run.error}
                  </span>
                </div>
              ) : (
                run.result && (
                  <>
                    <div className="pick-result-head">
                      {run.result.failed.length || run.result.settingsError || run.result.fileError ? (
                        <AlertTriangle size={18} className="is-warning" />
                      ) : (
                        <CheckCircle2 size={18} />
                      )}
                      <span>
                        {run.result.backedUp.length > 0 && `${plural(run.result.backedUp.length, 'game')} backed up`}
                        {run.result.backedUp.length > 0 && run.result.settings && ' · '}
                        {run.result.settings && 'settings saved'}
                        {run.result.failed.length > 0 && ` · ${run.result.failed.length} couldn't be backed up`}
                      </span>
                      <button className="link-btn" onClick={clearBackupResult}>
                        Dismiss
                      </button>
                    </div>
                    {run.result.file && (
                      <div className="pick-file">
                        <span className="path truncate selectable">{run.result.file}</span>
                        <button className="link-btn" onClick={() => run.result?.file && api.openPath(run.result.file)}>
                          Show in folder
                        </button>
                      </div>
                    )}
                    {(run.result.failed.length > 0 || run.result.settingsError || run.result.fileError) && (
                      <ul className="pick-failures">
                        {run.result.failed.map((f) => (
                          <li key={f.key}>
                            <strong>{f.title}</strong>
                            <span>{errorText(f.error)}</span>
                            <button className="link-btn" onClick={() => openGame(f.key)}>
                              Open game
                            </button>
                          </li>
                        ))}
                        {run.result.fileError && (
                          <li>
                            <strong>Backup file</strong>
                            <span>{errorText(run.result.fileError)}</span>
                          </li>
                        )}
                        {run.result.settingsError && (
                          <li>
                            <strong>Settings</strong>
                            <span>{errorText(run.result.settingsError)}</span>
                          </li>
                        )}
                      </ul>
                    )}
                  </>
                )
              )}
            </motion.div>
          )}
        </AnimatePresence>
        <div className="backup-dest">
          <span className="backup-dest-label">Save to</span>
          <span className="path truncate selectable" title={dest ?? ''}>
            {dest ?? '…'}
          </span>
          <Button size="sm" variant="ghost" icon={<FolderOpen size={14} />} onClick={changeDest} disabled={run.running}>
            Change…
          </Button>
        </div>
        <div className="backup-bar">
          {run.running ? (
            <div className="backup-bar-progress" role="status">
              <span className="truncate">
                {run.step ? (
                  <>
                    Backing up {run.step.index} of {run.step.total} · <strong>{run.step.title}</strong>
                  </>
                ) : (
                  'Saving settings…'
                )}
              </span>
            </div>
          ) : (
            <span className="backup-bar-summary">
              {count ? (
                <>
                  <strong>
                    <CountUp value={count} /> {count === 1 ? 'game' : 'games'}
                  </strong>{' '}
                  · <CountUp value={summary.bytes} format={formatBytes} /> of saves
                </>
              ) : (
                'No games selected'
              )}
              {includeSettings && <span className="faint">{count ? ' · and settings' : ' · settings only'}</span>}
            </span>
          )}
          <ProgressButton
            phase={run.running ? 'running' : (flash ?? 'idle')}
            progress={overall}
            icon={<DatabaseBackup size={16} />}
            disabled={nothing || !lib}
            onClick={start}
            runningLabel={run.step ? `Backing up ${run.step.index} of ${run.step.total}, ${run.step.title}` : 'Saving settings'}
            doneLabel="Backup finished"
          >
            {action}
          </ProgressButton>
        </div>
      </div>
    </div>
  );
}
