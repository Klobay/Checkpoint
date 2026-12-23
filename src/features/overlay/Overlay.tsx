import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { AnimatePresence, MotionConfig, motion, useReducedMotion } from 'motion/react';
import { Camera, CircleAlert, CircleCheck, ExternalLink, Pin, Play, Save, Square } from 'lucide-react';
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
import { capital, formatBytes, formatRelative, plural, storeName } from '../../lib/format';
import { backupKind } from '../../lib/saves';
import { moveFocus } from '../../lib/spatial';
import { ease } from '../../lib/motion';
import { FlagMark } from '../../components/FlagMark';
import { formatElapsed, nowPlaying, quickLaunch } from './session';
import { formatPlaytime } from '../../lib/stats';
import { padComboLabel } from '../../lib/overlaySettings';
import { useScreenshots } from '../screenshots/useScreenshots';

type Fx = (s: Sound) => void;
const always = () => true;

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
  const [frame, setFrame] = useState<number | null | undefined>(undefined);
  const [settings, setSettings] = useState<Settings | null>(null);
  const fx = useMemo(() => feedback(settings), [settings]);
  const fxRef = useRef(fx);
  fxRef.current = fx;

  useEffect(() => {
    document.documentElement.dataset.overlay = visible ? 'on' : 'off';
  }, [visible]);

  useEffect(() => {
    api.getSettings().then(setSettings, () => {});
    const offShown = api.overlay.onShown((id) => {
      setFrame(id);
      setOpened((n) => n + 1);
      setVisible(true);
      refresh();
      api.getSettings().then(
        (s) => {
          setSettings(s);
          feedback(s)('menuOpen');
        },
        () => {},
      );
    });
    const offHidden = api.overlay.onHidden(() => {
      setVisible(false);
      setFrame(undefined);
    });
    return () => {
      offShown();
      offHidden();
    };
  }, [api, refresh]);

  const close = useCallback(
    (restoreFocus = true) => {
      fxRef.current('menuClose');
      setVisible(false);
      window.setTimeout(() => api.overlay.hide(restoreFocus), reduced ? 0 : 180);
    },
    [api, reduced],
  );

  return (
    <>
      {frame !== undefined && (
        <div className="overlay-frame" aria-hidden="true">
          {frame !== null && <img src={api.overlay.frameUrl(frame)} alt="" draggable={false} onError={() => setFrame(null)} />}
        </div>
      )}
      <AnimatePresence>{visible && <OverlayPanel key={opened} close={close} fx={fx} settings={settings} />}</AnimatePresence>
    </>
  );
}

function OverlayPanel({ close, fx, settings }: { close(restoreFocus?: boolean): void; fx: Fx; settings: Settings | null }) {
  const { api, lib, backup, backingUp, toast } = useApp();
  const root = useRef<HTMLDivElement>(null);
  const games = useMemo(() => lib?.games ?? [], [lib]);
  const current = useMemo(() => nowPlaying(games), [games]);
  const rail = useMemo(() => quickLaunch(games, current?.key ?? null), [games, current]);
  // Without a game running, the first one is the big card.
  const others = current ? rail : rail.slice(1);
  const [sweeping, setSweeping] = useState(false);
  const [shooting, setShooting] = useState(false);
  const [flash, setFlash] = useState(0);

  const focusFirst = useCallback(() => {
    const el = root.current?.querySelector<HTMLElement>('[data-autofocus]') ?? root.current?.querySelector<HTMLElement>('[data-nav]');
    el?.focus();
  }, []);
  useEffect(() => {
    const t = window.setTimeout(focusFirst, 60);
    return () => window.clearTimeout(t);
    // The library can arrive after the overlay opens: Play shows up then and takes the focus.
  }, [focusFirst, current?.key, lib === null]);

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

  const screenshot = async () => {
    if (shooting) return;
    setShooting(true);
    setFlash((n) => n + 1);
    fx('select');
    try {
      const shot = await api.overlay.screenshot(current?.key ?? null);
      toast({ tone: 'success', title: 'Screenshot saved', detail: current ? `${current.title} · ${shot.name}` : shot.name });
      fx('switch');
    } catch (e) {
      toast({ tone: 'danger', title: "Couldn't save the screenshot", detail: errorText(e) });
      fx('error');
    } finally {
      setShooting(false);
    }
  };

  const { family } = useConsoleInput(
    (a) => {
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
      } else if (a === 'x') screenshot();
      else if (a === 'b' || a === 'menu') close();
    },
    { combo: settings?.overlayPad, active: always },
  );

  return (
    <motion.div
      ref={root}
      className="overlay"
      role="dialog"
      aria-modal="true"
      aria-label="Checkpoint overlay"
      onMouseMove={(e) => {
        const el = (e.target as HTMLElement).closest<HTMLElement>('[data-nav]');
        if (el && el !== document.activeElement && !el.hasAttribute('disabled')) el.focus({ preventScroll: true });
      }}
      initial={{ opacity: 0 }}
      animate={{ opacity: 1, transition: { duration: 0.18, ease } }}
      exit={{ opacity: 0, transition: { duration: 0.16, ease } }}
      onMouseDown={(e) => e.target === e.currentTarget && close()}
    >
      <AnimatePresence>
        {flash > 0 && (
          <motion.div
            key={flash}
            className="overlay-flash"
            aria-hidden="true"
            initial={{ opacity: 0.55 }}
            animate={{ opacity: 0, transition: { duration: 0.35, ease } }}
            exit={{ opacity: 0 }}
          />
        )}
      </AnimatePresence>
      <OverlayTop />

      <motion.div
        className="overlay-body"
        initial={{ y: 14 }}
        animate={{ y: 0, transition: { duration: 0.22, ease } }}
        onMouseDown={(e) => e.target === e.currentTarget && close()}
      >
        {current ? (
          <NowPlaying
            game={current}
            fx={fx}
            close={() => close()}
            backUp={() => backUp(current)}
            busy={backingUp.has(current.key)}
            screenshot={screenshot}
            shooting={shooting}
          />
        ) : (
          <Idle next={rail[0] ?? null} fx={fx} sweeping={sweeping} backUpChanged={backUpChanged} screenshot={screenshot} shooting={shooting} close={close} />
        )}

        <div className="overlay-side">{current ? <GameSide game={current} /> : <ActivityPanel />}</div>

        {others.length > 0 && (
          <section className="overlay-rail" aria-label="Other games">
            <h2 className="overlay-heading">{current ? 'Switch to' : 'More games'}</h2>
            <ul className="overlay-rail-list">
              {others.map((g) => (
                <RailTile key={g.key} game={g} fx={fx} close={close} />
              ))}
            </ul>
          </section>
        )}
      </motion.div>

      <OverlayHints
        family={family}
        hasGame={current !== null}
        backUp={current ? () => backUp(current) : backUpChanged}
        screenshot={screenshot}
        close={close}
        shortcut={settings?.overlayShortcut ?? 'Shift+F1'}
        combo={settings?.overlayPad ?? 'view+menu'}
      />
    </motion.div>
  );
}

function OverlayTop() {
  const now = useNow(10_000);
  return (
    <header className="overlay-top">
      <FlagMark size={30} />
      <time className="overlay-clock">{new Date(now).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}</time>
      <span className="overlay-date">{new Date(now).toLocaleDateString([], { weekday: 'long', day: 'numeric', month: 'long' })}</span>
    </header>
  );
}

interface ShotProps {
  screenshot(): void;
  shooting: boolean;
}

function ShotButton({ screenshot, shooting }: ShotProps) {
  return (
    <button className="console-btn" data-nav onClick={screenshot} disabled={shooting}>
      <Camera aria-hidden="true" />
      {shooting ? 'Saving…' : 'Screenshot'}
    </button>
  );
}

interface NowPlayingProps extends ShotProps {
  game: GameView;
  fx: Fx;
  close(): void;
  backUp(): void;
  busy: boolean;
}

function NowPlaying({ game, fx, close, backUp, busy, screenshot, shooting }: NowPlayingProps) {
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
      <div className="overlay-hero-body">
        <GameLogo game={game} className="console-game-logo" />
        <h1 className="overlay-title">{game.title}</h1>
        <p className="console-meta">
          <span className="console-live">Playing now</span>
          <span>{storeName(game.store)}</span>
        </p>
        <dl className="overlay-stats">
          <div>
            <dt>This session</dt>
            <dd>{game.playingSince ? <Elapsed since={game.playingSince} /> : 'Just started'}</dd>
          </div>
          <div>
            <dt>All time</dt>
            <dd>
              <Total game={game} />
            </dd>
          </div>
          <div>
            <dt>Save</dt>
            <dd className="truncate">{game.activeSave}</dd>
          </div>
          <div>
            <dt>Last backup</dt>
            <dd>{game.lastBackup ? formatRelative(game.lastBackup) : 'Never'}</dd>
          </div>
        </dl>
        <div className="console-actions">
          <button className="console-btn is-primary" data-nav data-autofocus onClick={close}>
            <Play fill="currentColor" aria-hidden="true" />
            Resume
          </button>
          <button className="console-btn" data-nav onClick={backUp} disabled={busy}>
            <Save aria-hidden="true" />
            {busy ? 'Backing up…' : 'Back up now'}
          </button>
          {canPlay(game) && (
            <button className="console-btn" data-nav onClick={stop} disabled={play.busy}>
              <Square fill="currentColor" aria-hidden="true" />
              Stop
            </button>
          )}
          <ShotButton screenshot={screenshot} shooting={shooting} />
          <button className="console-btn" data-nav onClick={() => api.overlay.openMain(game.key)}>
            <ExternalLink aria-hidden="true" />
            Game page
          </button>
        </div>
      </div>
      {play.picker}
    </section>
  );
}

function Idle({
  next,
  fx,
  sweeping,
  backUpChanged,
  screenshot,
  shooting,
  close,
}: { next: GameView | null; fx: Fx; sweeping: boolean; backUpChanged(): void; close(restoreFocus?: boolean): void } & ShotProps) {
  const { api } = useApp();
  const play = usePlay(next, () => close(false));
  const start = () => {
    if (!next || play.busy || play.waiting) return;
    fx('select');
    play.run();
  };
  return (
    <section className="overlay-hero">
      {next && (
        <div className="overlay-hero-art" aria-hidden="true">
          <Banner game={next} />
        </div>
      )}
      <div className="overlay-hero-body">
        {next && <GameLogo game={next} className="console-game-logo" />}
        <h1 className="overlay-title">{next?.title ?? 'No game is running'}</h1>
        <p className="console-meta">
          {next ? (
            <>
              {next.lastPlayed && <span>Played {formatRelative(next.lastPlayed)}</span>}
              <span>
                Save <b>{next.activeSave}</b>
              </span>
            </>
          ) : (
            'Add games in Checkpoint to start them from here.'
          )}
        </p>
        <div className="console-actions">
          {next && (
            <button className="console-btn is-primary" data-nav data-autofocus onClick={start} disabled={play.waiting}>
              <Play fill="currentColor" aria-hidden="true" />
              {play.waiting ? 'Starting…' : 'Play'}
            </button>
          )}
          <button className="console-btn" data-nav onClick={backUpChanged} disabled={sweeping}>
            <Save aria-hidden="true" />
            {sweeping ? 'Backing up…' : 'Back up changed games'}
          </button>
          <ShotButton screenshot={screenshot} shooting={shooting} />
          <button className="console-btn" data-nav onClick={() => api.overlay.openMain()}>
            <ExternalLink aria-hidden="true" />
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
    api.listSaves(game.key).then(
      (s) => live && setSaves(s),
      () => live && setSaves([]),
    );
    api.listBackups(game.key).then(
      (b) => live && setBackups(b.slice(0, 4)),
      () => live && setBackups([]),
    );
    return () => {
      live = false;
    };
  }, [api, game.key, backupsVersion]);

  return (
    <>
      <Panel title="Saves">
        {saves === null ? null : (
          <ul className="overlay-list">
            {saves.map((s) => (
              <li key={s.id} className={`overlay-row${s.active ? ' is-active' : ''}`}>
                <span className="overlay-row-main">
                  <span className="truncate">{s.name}</span>
                  <small>{s.active ? 'Playing now' : s.updated ? `Updated ${formatRelative(s.updated)}` : 'No files yet'}</small>
                </span>
              </li>
            ))}
          </ul>
        )}
        {saves !== null && saves.length > 1 && <p className="overlay-note">Stop the game to switch saves.</p>}
      </Panel>
      <ShotsPanel game={game} />
      <Panel title="Recent backups">
        {backups === null ? null : backups.length === 0 ? (
          <p className="overlay-note">No backups yet. Back up now to keep this session safe.</p>
        ) : (
          <ul className="overlay-list">
            {backups.map((b) => (
              <li key={b.id} className="overlay-row">
                <span className="overlay-row-main">
                  <span className="truncate">{b.label ?? capital(formatRelative(b.created))}</span>
                  <small>{[b.label && formatRelative(b.created), formatBytes(b.size), backupKind(b)].filter(Boolean).join(' · ')}</small>
                </span>
                {b.pinned && <Pin aria-label="Kept forever" />}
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
    api.getActivity().then(
      (a) => live && setItems(a.slice(0, 6)),
      () => live && setItems([]),
    );
    return () => {
      live = false;
    };
  }, [api, backupsVersion]);
  return (
    <Panel title="Recent activity">
      {items === null ? null : items.length === 0 ? (
        <p className="overlay-note">Backups and restores show up here.</p>
      ) : (
        <ul className="overlay-list">
          {items.map((a) => (
            <li key={a.id} className={`overlay-row${a.ok ? '' : ' is-bad'}`}>
              {a.ok ? <CircleCheck aria-hidden="true" /> : <CircleAlert aria-label="Failed" />}
              <span className="overlay-row-main">
                <span className="truncate">{a.title}</span>
                <small className="truncate">
                  {formatRelative(a.at)} · {a.detail}
                </small>
              </span>
            </li>
          ))}
        </ul>
      )}
    </Panel>
  );
}

function Panel({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <section className="overlay-panel">
      <h2 className="overlay-heading">{title}</h2>
      {children}
    </section>
  );
}

function RailTile({ game, fx, close }: { game: GameView; fx: Fx; close(restoreFocus?: boolean): void }) {
  const play = usePlay(game, () => close(false));
  const start = () => {
    if (play.busy || play.waiting) return;
    fx('select');
    play.run();
  };
  return (
    <li>
      <button className="console-tile" data-nav onClick={start} disabled={play.waiting} aria-label={`Play ${game.title}`}>
        <Cover game={game} eager />
      </button>
      {play.picker}
    </li>
  );
}

function OverlayHints({
  family,
  hasGame,
  backUp,
  screenshot,
  close,
  shortcut,
  combo,
}: {
  family: Family;
  hasGame: boolean;
  backUp(): void;
  screenshot(): void;
  close(): void;
  shortcut: string;
  combo: Settings['overlayPad'];
}) {
  return (
    <footer className="console-hints">
      <span className="overlay-how">
        {family === 'keyboard' && combo !== 'off' ? (
          `With a controller: hold ${padComboLabel(combo)}`
        ) : (
          <>
            With a keyboard:
            {shortcut.split('+').map((k) => (
              <kbd key={k} className="glyph glyph-key">
                {k}
              </kbd>
            ))}
          </>
        )}
      </span>
      <span className="console-hint">
        <Glyph action="a" family={family} /> Select
      </span>
      <button className="console-hint" onClick={screenshot} tabIndex={-1}>
        <Glyph action="x" family={family} /> Screenshot
      </button>
      <button className="console-hint" onClick={backUp} tabIndex={-1}>
        <Glyph action="y" family={family} /> {hasGame ? 'Back up now' : 'Back up changed'}
      </button>
      <button className="console-hint" onClick={() => close()} tabIndex={-1}>
        <Glyph action="b" family={family} /> Close
      </button>
    </footer>
  );
}

function Total({ game }: { game: GameView }) {
  const now = useNow(1000);
  const live = game.playingSince ? Math.max(0, now - Date.parse(game.playingSince)) / 1000 : 0;
  return <>{formatPlaytime(game.playtimeSecs + live)}</>;
}

function ShotsPanel({ game }: { game: GameView }) {
  const { api } = useApp();
  const { shots } = useScreenshots(game.key, 3);
  if (!shots || shots.length === 0) return null;
  return (
    <Panel title="Screenshots">
      <div className="overlay-shots">
        {shots.map((s) => (
          <img key={s.name} src={api.screenshotUrl(game.key, s.name, true)} alt={`Screenshot taken ${formatRelative(s.taken)}`} draggable={false} />
        ))}
      </div>
    </Panel>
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
