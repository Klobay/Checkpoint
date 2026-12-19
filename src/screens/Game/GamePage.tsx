import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { ChangeProgram, PlayButton } from '../../features/play/PlayButton';
import { canPlay, CLOSE_FIRST } from '../../features/play/play';
import { animate, motion } from 'motion/react';
import { ArrowLeft, FolderOpen, FolderPlus, ImageIcon, Info, RotateCcw, Save, Undo2 } from 'lucide-react';
import { useApp } from '../../app/store';
import type { GameView } from '../../api';
import { launcherCounts } from '../../lib/library';
import { Button } from '../../components/Button';
import { ProgressButton, useDoneFlash } from '../../components/ProgressButton';
import { StatusText } from '../../components/StatusDot';
import { formatBytes, formatRelative, plural, statusLine, statusTone, storeName } from '../../lib/format';
import { Cover } from '../../components/Cover';
import { useBackups } from '../../features/backups/useBackups';
import { SavesPanel } from '../../features/saves/SavesPanel';
import { RemoveGame } from './RemoveGame';
import { errorText } from '../../lib/errors';
import { EXPAND } from '../../lib/motion';
import { flip, getExpandOrigin, type ScreenTransition } from '../../lib/expand';

function explain(g: GameView): string {
  switch (g.status) {
    case 'protected':
      return `Your saves match the backup from ${formatRelative(g.lastBackup)}.`;
    case 'changed':
      return `Saves changed ${formatRelative(g.lastModified)}. The latest backup is from ${formatRelative(g.lastBackup)}.`;
    case 'neverBackedUp':
      return `${plural(g.fileCount, 'save file')} found. None are backed up yet.`;
    case 'restorable':
      return 'There are no saves for this game on this PC. Restore a backup to pick up where you left off.';
    case 'noSaves':
      return "Checkpoint couldn't find save files for this game. If you know where they are, add the folder.";
    case 'needsReview':
      return "The save folder changed in a way Checkpoint can't match to one of your saves. Say where the files belong, under Saves, before backing up.";
  }
}

/** The page for one game: what it is, where its saves are, and its saves. */
export function GamePage() {
  const { lib, selectedKey, navigate } = useApp();
  const game = lib?.games.find((g) => g.key === selectedKey) ?? null;

  // The game left the library (e.g. after a scan): go back to the list.
  useEffect(() => {
    if (lib && !game) navigate('library');
  }, [lib, game, navigate]);

  return game ? <GameBody game={game} /> : null;
}

function GameBody({ game }: { game: GameView }) {
  const { backup, backingUp, openRestore, openAddGame, api, navigate, launcher, lib, progress } = useApp();
  const [flash, showFlash] = useDoneFlash();
  const backTo = launcher === 'all' ? 'All games' : (launcherCounts(lib?.games ?? []).find((l) => l.value === launcher)?.label ?? 'All games');

  // Escape or Backspace (outside text fields and dialogs) goes back to the list.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement;
      if (e.defaultPrevented) return;
      if (t?.closest('input, textarea, [contenteditable], [role="dialog"]') || document.querySelector('.dialog')) return;
      if (e.key === 'Escape' || (e.key === 'Backspace' && !e.ctrlKey)) {
        e.preventDefault();
        navigate('library');
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [navigate]);
  const { list } = useBackups(game.key);
  const busy = backingUp.has(game.key);
  const latest = list?.[0];
  const hasSaves = game.fileCount > 0;

  const restoreLatest = () => latest && openRestore({ archive: latest.path, mode: 'vault', gameKey: game.key });
  const addFolder = () => openAddGame({ key: game.key, title: game.title });
  // When the game can be played and its saves are on disk, Play is the main action.
  const playFirst = canPlay(game) && ['protected', 'changed', 'neverBackedUp'].includes(game.status);
  const primary =
    game.status === 'restorable' ? (
      <Button
        variant="primary"
        icon={<RotateCcw size={16} />}
        onClick={restoreLatest}
        disabled={!latest || game.running}
        title={game.running ? CLOSE_FIRST : undefined}
      >
        Restore latest backup
      </Button>
    ) : game.status === 'needsReview' ? null : game.status === 'noSaves' ? (
      <Button variant="primary" icon={<FolderPlus size={16} />} onClick={addFolder}>
        Add save folder
      </Button>
    ) : (
      <ProgressButton
        phase={busy ? 'running' : (flash ?? 'idle')}
        progress={progress?.op === 'backup' && progress.label === game.title ? progress.done / Math.max(1, progress.total) : null}
        icon={<Save size={16} />}
        variant={playFirst ? 'secondary' : 'primary'}
        runningLabel={`Backing up ${game.title}`}
        doneLabel={`${game.title} backed up`}
        onClick={async () => {
          const r = await backup(game);
          if (r !== 'unchanged') showFlash(r === 'saved' ? 'success' : 'error');
        }}
      >
        Back up now
      </ProgressButton>
    );

  return (
    <div className="game-page">
      {/* The cover, blurred, as a soft light behind the page header. */}
      <ExpandVeil game={game} />
      <div className="game-backdrop" aria-hidden="true">
        <Cover game={game} eager />
      </div>
      <button className="back-link" onClick={() => navigate('library')}>
        <ArrowLeft size={15} />
        {backTo}
      </button>
      <header className="game-hero">
        <HeroCover game={game} />
        <div className="game-hero-info">
          <div className="detail-source">
            <span>{storeName(game.store)}</span>
            {game.installed && game.store !== 'manual' && <span className="faint">· Installed</span>}
          </div>
          <h1 className="detail-title">{game.title}</h1>
          {game.saveCount > 1 && (
            <div className="playing-line">
              Playing <strong>{game.activeSave}</strong> · {plural(game.saveCount, 'save')}
            </div>
          )}
          <StatusText tone={statusTone(game.status)}>{statusLine(game)}</StatusText>
          <p className="detail-explain">{explain(game)}</p>

          <div className="detail-actions">
            {playFirst && <PlayButton game={game} primary />}
            {primary}
            {!playFirst && <PlayButton game={game} />}
            {game.status !== 'restorable' && (
              <Button icon={<RotateCcw size={16} />} onClick={restoreLatest} disabled={!latest || game.running} title={game.running ? CLOSE_FIRST : undefined}>
                Restore…
              </Button>
            )}
            {game.status !== 'noSaves' && (
              <Button variant="ghost" icon={<FolderPlus size={16} />} onClick={addFolder}>
                Add folder
              </Button>
            )}
            <RemoveGame game={game} disabled={game.running} />
            <ChangeProgram game={game} />
          </div>
        </div>
      </header>
      <div className="game-columns">
        <SavesPanel game={game} />
        <aside className="game-facts">
          {hasSaves && (
            <dl className="facts">
              <div>
                <dt>Save size</dt>
                <dd>{formatBytes(game.size)}</dd>
              </div>
              <div>
                <dt>Files</dt>
                <dd>{game.fileCount}</dd>
              </div>
              <div>
                <dt>Last saved</dt>
                <dd>{formatRelative(game.lastModified)}</dd>
              </div>
              <div>
                <dt>Versions</dt>
                <dd>{game.backupCount}</dd>
              </div>
            </dl>
          )}

          {game.roots.length > 0 && (
            <div className="locations">
              <h3 className="section-label">Save location{game.roots.length > 1 ? 's' : ''}</h3>
              {game.roots.map((r) => (
                <div className="location" key={r.path}>
                  <span className="mono selectable location-path" title={r.template}>
                    {r.path}
                  </span>
                  <Button size="sm" variant="ghost" label="Open folder" icon={<FolderOpen size={14} />} onClick={() => api.openPath(r.path)} />
                </div>
              ))}
              {game.registryKeys.length > 0 && <div className="faint location-note">Also includes {plural(game.registryKeys.length, 'registry key')}.</div>}
            </div>
          )}

          <CoverControls game={game} />

          {game.store === 'xbox' && (
            <div className="callout callout-info">
              <Info size={16} />
              <span>Xbox app saves live in a protected container. Restoring works reliably on this PC with the same Microsoft account.</span>
            </div>
          )}
        </aside>
      </div>
    </div>
  );
}

/** Pick an image for the cover, or go back to the one found online. */
function CoverControls({ game }: { game: GameView }) {
  const { api, bumpCover, toast } = useApp();
  const [busy, setBusy] = useState(false);
  const run = async (work: () => Promise<unknown>, done: string) => {
    setBusy(true);
    try {
      await work();
      bumpCover(game.key);
      toast({ tone: 'success', title: done });
    } catch (e) {
      toast({ tone: 'danger', title: "Couldn't change the cover", detail: errorText(e) });
    } finally {
      setBusy(false);
    }
  };
  const change = async () => {
    const path = await api.pickImage();
    if (path) await run(() => api.setCover(game.key, path), 'Cover changed');
  };
  return (
    <div className="cover-controls">
      <h3 className="section-label">Cover</h3>
      <p className="faint">{game.customCover ? 'Using an image you picked.' : 'Found online by store ID or name. Pick your own if it looks wrong.'}</p>
      <div className="button-row">
        <Button size="sm" icon={<ImageIcon size={14} />} onClick={change} disabled={busy}>
          Change cover…
        </Button>
        {game.customCover && (
          <Button
            size="sm"
            variant="ghost"
            icon={<Undo2 size={14} />}
            onClick={() => run(() => api.resetCover(game.key), 'Using the cover found online')}
            disabled={busy}
          >
            Use the found cover
          </Button>
        )}
      </div>
    </div>
  );
}

/**
 * The page grows out of the card that was clicked; this cover travels from the
 * card's spot to its own while that happens, and back again on the way out.
 */
function HeroCover({ game }: { game: GameView }) {
  const { prevRoute } = useApp();
  const el = useRef<HTMLDivElement>(null);

  useLayoutEffect(() => {
    const o = getExpandOrigin();
    const node = el.current;
    if (!node || prevRoute !== 'library' || o?.key !== game.key || matchMedia('(prefers-reduced-motion: reduce)').matches) return;
    const f = flip(o.card, node.getBoundingClientRect());
    // Start on the card before the first paint, then travel home.
    node.style.transform = `translate(${f.x}px, ${f.y}px) scale(${f.scaleX}, ${f.scaleY})`;
    animate(node, { x: [f.x, 0], y: [f.y, 0], scaleX: [f.scaleX, 1], scaleY: [f.scaleY, 1] }, EXPAND);
    // Only on arrival.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  return (
    <motion.div
      ref={el}
      className="game-hero-art"
      variants={{
        // Leaving for the Library: land back on the card as the page shrinks into it.
        gone: (t?: ScreenTransition) => {
          const o = getExpandOrigin();
          if (t?.kind !== 'collapse' || !o || !el.current) return {};
          return { ...flip(o.card, el.current.getBoundingClientRect()), transition: EXPAND };
        },
      }}
      exit="gone"
    >
      <Cover game={game} className="game-hero-cover" eager />
    </motion.div>
  );
}

/**
 * The cover's art filling the page while it grows out of the card, dissolving
 * into the page on the way; on the way back it gathers again as the page shrinks.
 */
function ExpandVeil({ game }: { game: GameView }) {
  const { prevRoute } = useApp();
  const [arriving] = useState(() => {
    const o = getExpandOrigin();
    return prevRoute === 'library' && o?.key === game.key && !matchMedia('(prefers-reduced-motion: reduce)').matches;
  });
  return (
    <motion.div
      className="expand-veil"
      aria-hidden="true"
      initial={{ opacity: arriving ? 1 : 0 }}
      animate={{ opacity: 0, transition: { duration: EXPAND.duration * 0.75, ease: [0.4, 0, 0.2, 1], delay: EXPAND.duration * 0.15 } }}
      variants={{
        gone: (t?: ScreenTransition) =>
          t?.kind === 'collapse' ? { opacity: [0, 1], transition: { duration: EXPAND.duration * 0.8, ease: [0.4, 0, 0.2, 1] } } : {},
      }}
      exit="gone"
    >
      <Cover game={game} eager />
    </motion.div>
  );
}
