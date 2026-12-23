import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { PlayButton, useChangeProgram } from '../../features/play/PlayButton';
import { CLOSE_FIRST } from '../../features/play/play';
import { animate, motion } from 'motion/react';
import { AppWindow, ArrowLeft, FolderPlus, Info, MoreHorizontal, Pause, RotateCcw, Save, Wifi } from 'lucide-react';
import { errorText } from '../../lib/errors';
import { FavoriteButton } from '../../features/favorites/FavoriteButton';
import { ScreenshotsPanel } from '../../features/screenshots/ScreenshotsPanel';
import { formatPlaytime } from '../../lib/stats';
import { useApp, useProgress } from '../../app/store';
import type { GameView } from '../../api';
import { launcherCounts } from '../../lib/library';
import { Button } from '../../components/Button';
import { ProgressButton, useDoneFlash } from '../../components/ProgressButton';
import { PopupMenu, type PopupItem } from '../../components/PopupMenu';
import { Spinner } from '../../components/Spinner';
import { gameActions, pauseChoice } from '../../lib/gameActions';
import { StatusText } from '../../components/StatusDot';
import { formatBytes, formatRelative, plural, statusLine, statusTone, storeName } from '../../lib/format';
import { Cover } from '../../components/Cover';
import { Banner } from '../../components/Banner';
import { GameLogo } from '../../components/GameLogo';
import { useImageMenu } from '../../features/art/ImageMenu';
import { useBackups } from '../../features/backups/useBackups';
import { SavesPanel } from '../../features/saves/SavesPanel';
import { RemoveGame } from './RemoveGame';
import { SaveLocations } from './SaveLocations';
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
      if (g.suggestions.length > 0) return 'Checkpoint may have found them. Check the folders under "Where are the saves?".';
      return g.launch
        ? "Checkpoint couldn't find save files for this game yet. Add the folder, or press Play and Checkpoint watches where the game saves."
        : "Checkpoint couldn't find save files for this game. If you know where they are, add the folder.";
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
  const { api, toast, backup, backingUp, openRestore, openAddGame, navigate, launcher, lib } = useApp();
  const progress = useProgress();
  const [flash, showFlash] = useDoneFlash();
  const images = useImageMenu(game);
  const backTo = launcher === 'all' ? 'All games' : launcher === 'favorites' ? 'Favorites' : (launcherCounts(lib?.games ?? []).find((l) => l.value === launcher)?.label ?? 'All games');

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
  const changeProgram = useChangeProgram(game);
  const [pauseGames, setPauseGames] = useState<boolean | null>(null);
  useEffect(() => {
    api.getSettings().then(
      (s) => setPauseGames(s.pauseGames),
      () => {},
    );
  }, [api]);
  const actions = gameActions(game, pauseGames);
  const setPause = async (action: 'pause' | 'dontPause') => {
    try {
      await api.setGamePause(game.key, pauseChoice(action, pauseGames === true));
      toast({
        tone: 'success',
        title: action === 'pause' ? `${game.title} pauses behind Checkpoint` : `${game.title} keeps running behind Checkpoint`,
        detail: action === 'pause' ? undefined : 'It can still react to your controller while the overlay or console mode is open.',
      });
    } catch (e) {
      toast({ tone: 'danger', title: 'Choice not saved', detail: errorText(e) });
    }
  };
  const runBackup = async () => {
    const r = await backup(game);
    if (r !== 'unchanged') showFlash(r === 'saved' ? 'success' : 'error');
  };
  const closeFirst = game.running ? CLOSE_FIRST : undefined;

  const main =
    actions.main === 'restoreLatest' ? (
      <Button variant="primary" icon={<RotateCcw size={16} />} onClick={restoreLatest} disabled={!latest || game.running} title={closeFirst}>
        Restore latest backup
      </Button>
    ) : actions.main === 'addSaveFolder' ? (
      <Button variant="primary" icon={<FolderPlus size={16} />} onClick={addFolder}>
        Add save folder
      </Button>
    ) : actions.main === 'backup' ? (
      <ProgressButton
        phase={busy ? 'running' : (flash ?? 'idle')}
        progress={progress?.op === 'backup' && progress.label === game.title ? progress.done / Math.max(1, progress.total) : null}
        icon={<Save size={16} />}
        variant="primary"
        runningLabel={`Backing up ${game.title}`}
        doneLabel={`${game.title} backed up`}
        onClick={runBackup}
      >
        Back up now
      </ProgressButton>
    ) : null;

  const more: PopupItem[] = actions.menu.map((a) => {
    switch (a) {
      case 'backup':
        return { label: busy ? 'Backing up…' : 'Back up now', icon: <Save size={15} />, run: runBackup, disabled: busy };
      case 'restore':
        return { label: 'Restore…', icon: <RotateCcw size={15} />, run: restoreLatest, disabled: !latest || game.running, title: closeFirst };
      case 'addFolder':
        return { label: 'Add folder', icon: <FolderPlus size={15} />, run: addFolder };
      case 'changeProgram':
        return { label: 'Change program…', icon: <AppWindow size={15} />, run: changeProgram.open };
      case 'pause':
        return { label: 'Pause behind Checkpoint', icon: <Pause size={15} />, run: () => setPause('pause') };
      case 'dontPause':
        return { label: "Don't pause (online game)", icon: <Wifi size={15} />, run: () => setPause('dontPause') };
    }
  });

  return (
    <div className="game-page">
      <ExpandVeil game={game} />
      {/* The game's banner behind the page header (right-click the header to change it). */}
      <div className="game-backdrop" aria-hidden="true">
        <Banner game={game} />
      </div>
      <button className="back-link" onClick={() => navigate('library')}>
        <ArrowLeft size={15} />
        {backTo}
      </button>
      {/* The banner shows through here, with the game's logo on it, like a launcher's library page. */}
      <div className="game-stage" onContextMenu={images.open('banner')}>
        <GameLogo game={game} />
      </div>
      <header className="game-hero" onContextMenu={images.open('banner')}>
        <HeroCover game={game} onContextMenu={images.open('cover')} />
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
            {!main && <PlayButton game={game} primary />}
            {main}
            {main && <PlayButton game={game} />}
            <FavoriteButton game={game} />
            <RemoveGame game={game} disabled={game.running} />
            <MoreMenu game={game} items={more} busy={busy} />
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
                <dt>Backups</dt>
                <dd>{game.backupCount}</dd>
              </div>
              {game.playtimeSecs > 0 && (
                <div>
                  <dt>Played</dt>
                  <dd>{formatPlaytime(game.playtimeSecs)}</dd>
                </div>
              )}
            </dl>
          )}

          <ScreenshotsPanel game={game} />

          <SaveLocations game={game} />

          {game.store === 'xbox' && (
            <div className="callout callout-info">
              <Info size={16} />
              <span>Xbox app saves live in a protected container. Restoring works reliably on this PC with the same Microsoft account.</span>
            </div>
          )}
        </aside>
      </div>
      {images.menu}
      {changeProgram.picker}
    </div>
  );
}

const MORE_WIDTH = 220;

/** The "⋯" button at the end of the actions, with the game's less used actions. */
function MoreMenu({ game, items, busy }: { game: GameView; items: PopupItem[]; busy: boolean }) {
  const [at, setAt] = useState<{ x: number; y: number } | null>(null);
  const button = useRef<HTMLButtonElement>(null);
  if (items.length === 0) return null;
  const toggle = () => {
    if (at) return setAt(null);
    const r = button.current!.getBoundingClientRect();
    setAt({ x: Math.max(8, r.right - MORE_WIDTH), y: r.bottom + 6 });
  };
  return (
    <>
      <button
        ref={button}
        className={`btn btn-ghost more-btn${at ? ' is-open' : ''}`}
        aria-label={busy ? `More actions for ${game.title} (backing up)` : `More actions for ${game.title}`}
        title="More"
        aria-haspopup="menu"
        aria-expanded={at !== null}
        onClick={toggle}
      >
        {busy ? <Spinner size={16} /> : <MoreHorizontal size={18} />}
      </button>
      <PopupMenu
        at={at}
        items={items}
        label={`More actions for ${game.title}`}
        width={MORE_WIDTH}
        origin="right top"
        anchor={button}
        onClose={() => {
          setAt(null);
          button.current?.focus();
        }}
      />
    </>
  );
}

/**
 * The page grows out of the card that was clicked; this cover travels from the
 * card's spot to its own while that happens, and back again on the way out.
 */
function HeroCover({ game, onContextMenu }: { game: GameView; onContextMenu(e: React.MouseEvent): void }) {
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
      onContextMenu={onContextMenu}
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
