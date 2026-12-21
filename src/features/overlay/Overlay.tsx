import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { AnimatePresence, MotionConfig, motion, useReducedMotion } from 'motion/react';
import { Archive, Clock3, ExternalLink, Gamepad2, HardDriveDownload, Play, Save, Square } from 'lucide-react';
import { inTauri, type ActivityEntry, type Api, type BackupEntry, type GameView, type SaveView, type Settings } from '../../api';
import { AppProvider, useApp } from '../../app/store';
import { Toasts } from '../../app/Toasts';
import { Banner } from '../../components/Banner';
import { Cover } from '../../components/Cover';
import { GameLogo } from '../../components/GameLogo';
import { ConfirmDialog } from '../confirm/ConfirmDialog';
import { feedback } from '../console/consoleContext';
import { Glyph } from '../console/Glyph';
import type { Family } from '../console/navigation';
import type { Sound } from '../console/sounds';
import { useConsoleInput } from '../console/useConsoleInput';
import { usePlay } from '../play/PlayButton';
import { canPlay } from '../play/play';
import { errorText } from '../../lib/errors';
import { formatBytes, formatRelative, plural, storeName } from '../../lib/format';
import { moveFocus } from '../../lib/spatial';
import { ease } from '../../lib/motion';
import logo from '../../assets/logo-mark.svg';
import { formatElapsed, nowPlaying, quickLaunch } from './session';

type Fx = (s: Sound) => void;

export function Overlay({ api }: { api: Api }) {
  return (
    <AppProvider api={api} surface="overlay">
      <MotionConfig reducedMotion="user">
        <OverlayRoot />
        <ConfirmDialog />
        <Toasts />
      </MotionConfig>
    </AppProvider>
  );
}

function OverlayRoot() {
  const { api, refresh } = useApp();
  const reduced = useReducedMotion() ?? false;
  const [visible, setVisible] = useState(() => !inTauri && new URLSearchParams(window.location.search).has('overlay'));
  const [opened, setOpened] = useState(0);
  const [settings, setSettings] = useState<Settings | null>(null);
  const fx = useMemo(() => feedback(settings), [settings]);
  const fxRef = useRef(fx);
  fxRef.current = fx;

  useEffect(() => {
    document.documentElement.dataset.overlay = visible ? 'on' : 'off';
  }, [visible]);

  useEffect(() => {
    api.getSettings().then(setSettings, () => {});
    const offShown = api.overlay.onShown(() => {
      setOpened((n) => n + 1);
      setVisible(true);
      refresh();
      api.getSettings().then((s) => {
        setSettings(s);
        feedback(s)('menuOpen');
      }, () => {});
    });
    const offHidden = api.overlay.onHidden(() => setVisible(false));
    return () => {
      offShown();
      offHidden();
    };
  }, [api, refresh]);

  const close = useCallback(() => {
    fxRef.current('menuClose');
    setVisible(false);
    window.setTimeout(() => api.overlay.hide(), reduced ? 0 : 180);
  }, [api, reduced]);

  return <AnimatePresence>{visible && <OverlayPanel key={opened} close={close} fx={fx} />}</AnimatePresence>;
}

function OverlayPanel({ close, fx }: { close(): void; fx: Fx }) {
  const { api, lib, backup, backingUp, toast } = useApp();
  const root = useRef<HTMLDivElement>(null);
  const games = useMemo(() => lib?.games ?? [], [lib]);
  const current = useMemo(() => nowPlaying(games), [games]);
  const rail = useMemo(() => quickLaunch(games, current?.key ?? null), [games, current]);
  const [sweeping, setSweeping] = useState(false);

  const focusFirst = useCallback(() => {
    const el = root.current?.querySelector<HTMLElement>('[data-autofocus]') ?? root.current?.querySelector<HTMLElement>('[data-nav]');
    el?.focus();
  }, []);
  useEffect(() => {
    const t = window.setTimeout(focusFirst, 60);
    return () => window.clearTimeout(t);
  }, [focusFirst, current?.key]);

  const backUp = async (g: GameView) => {
    if (backingUp.has(g.key)) return;
    fx('select');
    const r = await backup(g);
    fx(r === 'failed' ? 'error' : 'switch');
  };

  const backUpChanged = async () => {
    if (sweeping) return;
    fx('select');
    setSweeping(true);
    try {
      const done = await api.backupAllChanged();
      toast(done.length ? { tone: 'success', title: `${plural(done.length, 'game')} backed up` } : { tone: 'info', title: 'Everything is already backed up' });
      fx('switch');
    } catch (e) {
      toast({ tone: 'danger', title: "Couldn't back up your games", detail: errorText(e) });
      fx('error');
    } finally {
      setSweeping(false);
    }
  };

  const { family } = useConsoleInput((a) => {
    const inside = root.current?.contains(document.activeElement) ?? false;
    if (a === 'left' || a === 'right' || a === 'up' || a === 'down') {
      const items = [...(root.current?.querySelectorAll<HTMLElement>('[data-nav]:not([disabled])') ?? [])];
      const moved = inside ? moveFocus(items, a) : (focusFirst(), true);
      fx(moved ? 'move' : 'edge');
    } else if (a === 'a') {
      if (inside) (document.activeElement as HTMLElement).click();
      else focusFirst();
    } else if (a === 'y') {
      if (current) backUp(current);
      else backUpChanged();
    } else if (a === 'b' || a === 'menu') close();
  });

  return (
    <motion.div
      ref={root}
      className="overlay"
      role="dialog"
      aria-modal="true"
      aria-label="Checkpoint overlay"
      initial={{ opacity: 0 }}
      animate={{ opacity: 1, transition: { duration: 0.18, ease } }}
      exit={{ opacity: 0, transition: { duration: 0.16, ease } }}
      onMouseDown={(e) => e.target === e.currentTarget && close()}
    >
      <OverlayTop current={current} close={close} />

      <motion.div
        className="overlay-body"
        initial={{ opacity: 0, y: 14, scale: 0.985 }}
        animate={{ opacity: 1, y: 0, scale: 1, transition: { duration: 0.24, ease } }}
        exit={{ opacity: 0, y: 8, transition: { duration: 0.14, ease } }}
        onMouseDown={(e) => e.target === e.currentTarget && close()}
      >
        {current ? (
          <NowPlaying game={current} fx={fx} backUp={() => backUp(current)} busy={backingUp.has(current.key)} />
        ) : (
          <Idle next={rail[0] ?? null} fx={fx} sweeping={sweeping} backUpChanged={backUpChanged} />
        )}

        <div className="overlay-side">{current ? <GameSide game={current} /> : <ActivityPanel />}</div>

        {rail.length > 0 && (
          <section className="overlay-rail" aria-label="Jump into">
            <h2 className="overlay-heading">{current ? 'Switch to' : 'Jump into'}</h2>
            <ul className="overlay-rail-list">
              {rail.map((g, i) => (
                <RailTile key={g.key} game={g} index={i} fx={fx} />
              ))}
            </ul>
          </section>
        )}
      </motion.div>

      <OverlayHints family={family} hasGame={current !== null} close={close} />
    </motion.div>
  );
}

function OverlayTop({ current, close }: { current: GameView | null; close(): void }) {
  const now = useNow(10_000);
  return (
    <header className="overlay-top">
      <div className="overlay-brand">
        <img src={logo} alt="" width={30} height={30} draggable={false} />
        <span className="overlay-wordmark">CHECKPOINT</span>
      </div>
      {current && (
        <div className="overlay-top-game">
          <span className="overlay-live-dot" aria-hidden="true" />
          <span className="truncate">{current.title}</span>
        </div>
      )}
      <div className="overlay-top-right">
        <time className="overlay-clock">{new Date(now).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}</time>
        <span className="overlay-date">{new Date(now).toLocaleDateString([], { weekday: 'short', day: 'numeric', month: 'short' })}</span>
        <button className="overlay-close" onClick={close} tabIndex={-1} aria-label="Close the overlay">
          <kbd>Shift</kbd>
          <span>+</span>
          <kbd>F1</kbd>
        </button>
      </div>
    </header>
  );
}

function NowPlaying({ game, fx, backUp, busy }: { game: GameView; fx: Fx; backUp(): void; busy: boolean }) {
  const { api } = useApp();
  const play = usePlay(game);
  const stop = () => {
    fx('select');
    play.run();
  };
  return (
    <section className="overlay-hero">
      <div className="overlay-hero-art" aria-hidden="true">
        <Banner game={game} />
      </div>
      <div className="overlay-hero-cover">
        <Cover game={game} eager />
      </div>
      <div className="overlay-hero-body">
        <span className="overlay-eyebrow is-live">
          <span className="overlay-live-dot" aria-hidden="true" />
          Playing now · {storeName(game.store)}
        </span>
        <GameLogo game={game} className="overlay-logo" />
        <h1 className="overlay-title">{game.title}</h1>
        <dl className="overlay-stats">
          <div>
            <dt>
              <Clock3 size={15} aria-hidden="true" /> This session
            </dt>
            <dd className="tabular">{game.playingSince ? <Elapsed since={game.playingSince} /> : 'Just started'}</dd>
          </div>
          <div>
            <dt>
              <Save size={15} aria-hidden="true" /> Save
            </dt>
            <dd className="truncate">{game.activeSave}</dd>
          </div>
          <div>
            <dt>
              <Archive size={15} aria-hidden="true" /> Last backup
            </dt>
            <dd>{game.lastBackup ? formatRelative(game.lastBackup) : 'Never'}</dd>
          </div>
        </dl>
        <div className="overlay-actions">
          <button className="overlay-btn is-primary" data-nav data-autofocus onClick={backUp} disabled={busy}>
            <HardDriveDownload size={20} aria-hidden="true" />
            {busy ? 'Backing up…' : 'Back up now'}
          </button>
          {canPlay(game) && (
            <button className="overlay-btn is-danger" data-nav onClick={stop} disabled={play.busy}>
              <Square size={16} fill="currentColor" aria-hidden="true" />
              Stop game
            </button>
          )}
          <button className="overlay-btn" data-nav onClick={() => api.overlay.openMain(game.key)}>
            <ExternalLink size={18} aria-hidden="true" />
            Open in Checkpoint
          </button>
        </div>
      </div>
      {play.picker}
    </section>
  );
}

function Idle({ next, fx, sweeping, backUpChanged }: { next: GameView | null; fx: Fx; sweeping: boolean; backUpChanged(): void }) {
  const { api } = useApp();
  const play = usePlay(next);
  const start = () => {
    if (!next || play.busy || play.waiting) return;
    fx('select');
    play.run();
  };
  return (
    <section className="overlay-hero is-idle">
      {next && (
        <div className="overlay-hero-art is-soft" aria-hidden="true">
          <Banner game={next} />
        </div>
      )}
      <div className="overlay-hero-body">
        <span className="overlay-eyebrow">Nothing running</span>
        <h1 className="overlay-title">{next ? `Pick up ${next.title}?` : 'Ready when you are'}</h1>
        <p className="overlay-lede">
          {next
            ? next.lastPlayed
              ? `Last played ${formatRelative(next.lastPlayed)}, on ${next.activeSave}.`
              : `On ${next.activeSave}.`
            : 'Add games in Checkpoint to start them from here.'}
        </p>
        <div className="overlay-actions">
          {next && (
            <button className="overlay-btn is-primary" data-nav data-autofocus onClick={start} disabled={play.waiting}>
              <Play size={20} fill="currentColor" aria-hidden="true" />
              {play.waiting ? 'Starting…' : `Play ${next.title}`}
            </button>
          )}
          <button className="overlay-btn" data-nav onClick={backUpChanged} disabled={sweeping}>
            <HardDriveDownload size={20} aria-hidden="true" />
            {sweeping ? 'Backing up…' : 'Back up changed games'}
          </button>
          <button className="overlay-btn" data-nav onClick={() => api.overlay.openMain()}>
            <ExternalLink size={18} aria-hidden="true" />
            Open Checkpoint
          </button>
        </div>
      </div>
      {play.picker}
    </section>
  );
}

function GameSide({ game }: { game: GameView }) {
  const { api, backupsVersion } = useApp();
  const [saves, setSaves] = useState<SaveView[] | null>(null);
  const [backups, setBackups] = useState<BackupEntry[] | null>(null);
  useEffect(() => {
    let live = true;
    api.listSaves(game.key).then((s) => live && setSaves(s), () => live && setSaves([]));
    api.listBackups(game.key).then((b) => live && setBackups(b.slice(0, 4)), () => live && setBackups([]));
    return () => {
      live = false;
    };
  }, [api, game.key, backupsVersion]);

  return (
    <>
      <Panel title="Saves" index={0}>
        {saves === null ? (
          <Skeleton rows={2} />
        ) : (
          <ul className="overlay-list">
            {saves.map((s) => (
              <li key={s.id} className={`overlay-row${s.active ? ' is-active' : ''}`}>
                <span className="overlay-row-main">
                  <span className="overlay-row-title truncate">{s.name}</span>
                  <span className="overlay-row-meta">{s.updated ? `Updated ${formatRelative(s.updated)}` : 'No files yet'}</span>
                </span>
                {s.active && <span className="overlay-tag">In use</span>}
              </li>
            ))}
          </ul>
        )}
        {saves !== null && saves.length > 1 && <p className="overlay-note">Stop the game to switch saves.</p>}
      </Panel>
      <Panel title="Recent backups" index={1}>
        {backups === null ? (
          <Skeleton rows={3} />
        ) : backups.length === 0 ? (
          <p className="overlay-note">No backups yet. Back up now to keep this session safe.</p>
        ) : (
          <ul className="overlay-list">
            {backups.map((b) => (
              <li key={b.id} className="overlay-row">
                <span className="overlay-row-main">
                  <span className="overlay-row-title truncate">{b.label ?? backupKind(b.kind)}</span>
                  <span className="overlay-row-meta">
                    {formatRelative(b.created)} · {formatBytes(b.size)}
                  </span>
                </span>
                {b.pinned && <span className="overlay-tag is-quiet">Pinned</span>}
              </li>
            ))}
          </ul>
        )}
      </Panel>
    </>
  );
}

function ActivityPanel() {
  const { api, backupsVersion } = useApp();
  const [items, setItems] = useState<ActivityEntry[] | null>(null);
  useEffect(() => {
    let live = true;
    api.getActivity().then((a) => live && setItems(a.slice(0, 6)), () => live && setItems([]));
    return () => {
      live = false;
    };
  }, [api, backupsVersion]);
  return (
    <Panel title="Recent activity" index={0} grow>
      {items === null ? (
        <Skeleton rows={4} />
      ) : items.length === 0 ? (
        <p className="overlay-note">Backups and restores show up here.</p>
      ) : (
        <ul className="overlay-list">
          {items.map((a) => (
            <li key={a.id} className="overlay-row">
              <span className={`overlay-dot${a.ok ? '' : ' is-bad'}`} aria-hidden="true" />
              <span className="overlay-row-main">
                <span className="overlay-row-title truncate">{a.title}</span>
                <span className="overlay-row-meta truncate">
                  {formatRelative(a.at)} · {a.detail}
                </span>
              </span>
            </li>
          ))}
        </ul>
      )}
    </Panel>
  );
}

function Panel({ title, index, grow, children }: { title: string; index: number; grow?: boolean; children: React.ReactNode }) {
  return (
    <motion.section
      className={`overlay-panel${grow ? ' is-grow' : ''}`}
      initial={{ opacity: 0, x: 12 }}
      animate={{ opacity: 1, x: 0, transition: { duration: 0.22, ease, delay: 0.04 + index * 0.04 } }}
    >
      <h2 className="overlay-heading">{title}</h2>
      {children}
    </motion.section>
  );
}

function RailTile({ game, index, fx }: { game: GameView; index: number; fx: Fx }) {
  const play = usePlay(game);
  const start = () => {
    if (play.busy || play.waiting) return;
    fx('select');
    play.run();
  };
  return (
    <motion.li initial={{ opacity: 0, y: 12 }} animate={{ opacity: 1, y: 0, transition: { duration: 0.22, ease, delay: 0.08 + Math.min(index, 7) * 0.03 } }}>
      <button className="overlay-tile" data-nav onClick={start} disabled={play.waiting} aria-label={`Play ${game.title}`}>
        <span className="overlay-tile-art">
          <Cover game={game} />
          <span className="overlay-tile-play" aria-hidden="true">
            <Play size={18} fill="currentColor" />
          </span>
        </span>
        <span className="overlay-tile-title truncate">{play.waiting ? 'Starting…' : game.title}</span>
      </button>
      {play.picker}
    </motion.li>
  );
}

function OverlayHints({ family, hasGame, close }: { family: Family; hasGame: boolean; close(): void }) {
  return (
    <footer className="overlay-hints">
      <span className="overlay-hint-combo">
        {family === 'keyboard' ? (
          <>
            <Gamepad2 size={18} aria-hidden="true" /> Hold View + Menu on a controller to open this anywhere
          </>
        ) : (
          <>
            <kbd className="glyph glyph-key">Shift</kbd>
            <kbd className="glyph glyph-key">F1</kbd> opens this from the keyboard
          </>
        )}
      </span>
      <span className="overlay-hint">
        <Glyph action="a" family={family} /> Select
      </span>
      <span className="overlay-hint">
        <Glyph action="y" family={family} /> {hasGame ? 'Back up now' : 'Back up changed'}
      </span>
      <button className="overlay-hint" onClick={close} tabIndex={-1}>
        <Glyph action="b" family={family} /> Close
      </button>
    </footer>
  );
}

function Skeleton({ rows }: { rows: number }) {
  return (
    <div className="overlay-skeleton" aria-hidden="true">
      {Array.from({ length: rows }, (_, i) => (
        <span key={i} />
      ))}
    </div>
  );
}

function Elapsed({ since }: { since: string }) {
  const now = useNow(1000);
  return <>{formatElapsed(now - Date.parse(since))}</>;
}

function useNow(every: number) {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const t = window.setInterval(() => setNow(Date.now()), every);
    return () => window.clearInterval(t);
  }, [every]);
  return now;
}

function backupKind(kind: BackupEntry['kind']): string {
  switch (kind) {
    case 'manual':
      return 'Backed up by you';
    case 'scheduled':
      return 'Automatic backup';
    case 'safety':
      return 'Safety backup';
    case 'imported':
      return 'Imported';
  }
}
