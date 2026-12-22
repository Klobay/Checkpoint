import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { AnimatePresence, motion, useReducedMotion } from 'motion/react';
import { Gamepad2, Star, X } from 'lucide-react';
import type { GameView, SaveView, Settings } from '../../api';
import { useApp } from '../../app/store';
import { Banner } from '../../components/Banner';
import { Cover } from '../../components/Cover';
import { GameLogo } from '../../components/GameLogo';
import { formatRelative, statusLine, storeName } from '../../lib/format';
import { dur, ease } from '../../lib/motion';
import { saveMeta } from '../../lib/saves';
import { formatPlaytime } from '../../lib/stats';
import { canPlay } from '../play/play';
import { usePlay } from '../play/PlayButton';
import { useResume } from '../play/useResume';
import { useSaves } from '../saves/useSaves';
import { useSwitchSave } from '../saves/useSwitchSave';
import { FlagMark } from '../../components/FlagMark';
import { gridGames, gridMove, nextIndex, nextTab, rowGames, TABS, tabGames, type ConsoleTab, type Family } from './navigation';
import { Glyph } from './Glyph';
import { useConsoleInput } from './useConsoleInput';
import { showPointer } from '../../lib/pointer';
import { ConsoleContext, feedback, useConsole, type Handler, type HandlerRef, type Hint } from './consoleContext';
import { ConsoleMenu } from './ConsoleMenu';
import { ConsoleStats } from './ConsoleStats';
import { useFavorite } from '../favorites/useFavorite';

const TILE = 176;
const GAP = 20;
const GRID_TILE = 150;
const GRID_GAP = 22;
const fade = { duration: dur.slow, ease };

/**
 * Where console mode is in opening or closing. A black curtain hides the window going full
 * screen (Windows can't animate that), so the change looks like one smooth move:
 * covering → (full screen) → on → closing → (windowed) → off.
 */
type Phase = 'off' | 'covering' | 'on' | 'closing';

const wait = (ms: number) => new Promise((r) => window.setTimeout(r, ms));
/** Until the window has changed size (or 400 ms, if it doesn't), then a frame more for layout. */
const settle = () =>
  new Promise<void>((resolve) => {
    const done = () => {
      window.clearTimeout(t);
      window.removeEventListener('resize', done);
      window.setTimeout(resolve, 60);
    };
    const t = window.setTimeout(done, 400);
    window.addEventListener('resize', done);
  });

/** Console mode: the library full screen, for a controller, in the style of a console's home. */
export function ConsoleMode() {
  const { consoleMode, setConsoleMode, api } = useApp();
  const reduced = useReducedMotion() ?? false;
  const [phase, setPhase] = useState<Phase>('off');
  const [settings, setSettings] = useState<Settings | null>(null);
  const fx = useMemo(() => feedback(settings), [settings]);
  const fxRef = useRef(fx);
  fxRef.current = fx;
  const run = useRef(0);
  const phaseRef = useRef(phase);
  phaseRef.current = phase;

  useEffect(() => {
    if (consoleMode) api.getSettings().then(setSettings);
  }, [consoleMode, api]);

  // The game behind is paused from the first moment, and goes on as soon as this closes.
  useEffect(() => api.setConsoleMode(consoleMode), [consoleMode, api]);

  // Each change of mind starts a new sequence; an older one stops at its next step.
  useEffect(() => {
    const id = ++run.current;
    const alive = () => run.current === id;
    (async () => {
      if (consoleMode) {
        setPhase('covering');
        await wait(reduced ? 120 : 200);
        if (!alive()) return;
        api.window.setFullscreen(true);
        await settle();
        if (!alive()) return;
        setPhase('on');
        fxRef.current('open');
      } else if (phaseRef.current !== 'off') {
        fxRef.current('close');
        setPhase('closing');
        await wait(reduced ? 120 : 200);
        api.window.setFullscreen(false);
        await settle();
        if (!alive()) return;
        setPhase('off');
      }
    })();
  }, [consoleMode, api, reduced]);

  // The desktop steps back while console mode is in front.
  useEffect(() => {
    document.documentElement.dataset.console = phase;
    if (phase === 'off') showPointer();
    return () => void delete document.documentElement.dataset.console;
  }, [phase]);

  const saveSeq = useRef(0);
  const saveSettings = useCallback(
    (next: Settings) => {
      const seq = ++saveSeq.current;
      setSettings(next);
      api.saveSettings(next).then(
        (saved) => seq === saveSeq.current && setSettings(saved),
        () => fxRef.current('error'),
      );
    },
    [api],
  );
  const ctx = useMemo(() => ({ fx, settings, saveSettings }), [fx, settings, saveSettings]);

  return (
    <ConsoleContext.Provider value={ctx}>
      <AnimatePresence>{phase === 'on' && <ConsoleShell key="console" exit={() => setConsoleMode(false)} />}</AnimatePresence>
      <AnimatePresence>
        {(phase === 'covering' || phase === 'closing') && (
          <motion.div
            key="curtain"
            className="console-curtain"
            aria-hidden="true"
            initial={{ opacity: 0 }}
            animate={{ opacity: 1, transition: { duration: reduced ? 0.1 : 0.18, ease } }}
            exit={{ opacity: 0, transition: { duration: reduced ? 0.1 : 0.22, ease } }}
          />
        )}
      </AnimatePresence>
    </ConsoleContext.Provider>
  );
}

type Focus = { zone: 'row' | 'grid'; row: number; grid: number };
const START: Focus = { zone: 'row', row: 0, grid: 0 };

function ConsoleShell({ exit }: { exit(): void }) {
  const { lib, api } = useApp();
  const { fx, settings } = useConsole();
  const reduced = useReducedMotion() ?? false;
  const games = useMemo(() => lib?.games ?? [], [lib]);
  const [tab, setTab] = useState<ConsoleTab>(() => (tabGames(games, 'recent').length > 0 ? 'recent' : 'installed'));
  const list = useMemo(() => tabGames(games, tab), [games, tab]);
  const row = useMemo(() => rowGames(list), [list]);
  const grid = useMemo(() => gridGames(games), [games]);
  const [focus, setFocus] = useState<Focus>(START);
  const [opened, setOpened] = useState<{ key: string; saves: boolean } | null>(null);
  const [menu, setMenu] = useState(false);
  // The logo for a moment, then the console.
  const [intro, setIntro] = useState(!reduced);
  useEffect(() => {
    const t = window.setTimeout(() => setIntro(false), 520);
    return () => window.clearTimeout(t);
  }, []);

  const rowAt = Math.min(focus.row, Math.max(0, row.length - 1));
  const gridAt = Math.min(focus.grid, Math.max(0, grid.length - 1));
  const game = (focus.zone === 'row' ? row[rowAt] : grid[gridAt]) ?? null;
  const openedGame = opened ? (games.find((g) => g.key === opened.key) ?? null) : null;
  useEffect(() => {
    if (opened && lib && !openedGame) setOpened(null);
  }, [opened, lib, openedGame]);
  useEffect(() => api.overlay.onOpenGame((key) => setOpened({ key, saves: false })), [api]);
  const shown = openedGame ?? game;

  // The screen in front handles the controller.
  const handler = useRef<Handler>(() => {});
  const { family, connected } = useConsoleInput((a, from) => !intro && handler.current(a, from), settings?.overlayPad);

  // A game starting or ending, wherever it was started from.
  const running = useRef<Set<string> | null>(null);
  useEffect(() => {
    const now = new Set(games.filter((g) => g.running).map((g) => g.key));
    const before = running.current;
    running.current = now;
    if (!before) return;
    if ([...now].some((k) => !before.has(k))) fx('play');
    else if ([...before].some((k) => !now.has(k))) fx('stop');
  }, [games, fx]);

  const switchTab = (delta: number) => {
    fx('tab');
    setTab((t) => nextTab(t, delta));
    setFocus(START);
  };
  const openMenu = () => {
    fx('menuOpen');
    setMenu(true);
  };
  const closeMenu = () => {
    fx('menuClose');
    setMenu(false);
  };
  const open = (key: string, saves = false) => {
    fx('select');
    setOpened({ key, saves });
  };

  return (
    <motion.div
      className="console"
      role="dialog"
      aria-modal="true"
      aria-label="Console mode"
      // Revealed by the curtain lifting, and hidden by it falling: it needs no fade of its own.
      initial={false}
      exit={{ opacity: 1, transition: { duration: 0.2 } }}
    >
      <div className="console-bg" aria-hidden="true">
        <AnimatePresence initial={false}>
          {shown && !intro && (
            <motion.div
              key={shown.key}
              className="console-bg-image"
              initial={{ opacity: 0, scale: reduced ? 1 : 1.03 }}
              animate={{ opacity: 1, scale: 1, transition: { duration: 0.5, ease } }}
              exit={{ opacity: 0, transition: fade }}
            >
              <Banner game={shown} />
            </motion.div>
          )}
        </AnimatePresence>
      </div>

      <AnimatePresence>
        {intro && (
          <motion.div
            key="intro"
            className="console-intro"
            aria-hidden="true"
            initial={{ opacity: 0, scale: 0.82 }}
            animate={{ opacity: 1, scale: 1, transition: { duration: 0.32, ease: [0.2, 0.9, 0.3, 1.25] } }}
            exit={{ opacity: 0, scale: 1.08, transition: { duration: 0.22, ease } }}
          >
            <FlagMark size={120} />
          </motion.div>
        )}
      </AnimatePresence>

      {!intro && (
        <>
          <motion.header className="console-top" initial={{ opacity: 0, y: -12 }} animate={{ opacity: 1, y: 0, transition: fade }}>
            <FlagMark className="console-logo" size={46} />
            {!openedGame && (
              <nav className="console-tabs" aria-label="Games">
                <Glyph action="lb" family={family} />
                {TABS.map((t) => (
                  <button
                    key={t.value}
                    className={`console-tab${t.value === tab ? ' is-active' : ''}`}
                    aria-pressed={t.value === tab}
                    onClick={() => {
                      if (t.value === tab) return;
                      fx('tab');
                      setTab(t.value);
                      setFocus(START);
                    }}
                  >
                    {t.label}
                  </button>
                ))}
                <Glyph action="rb" family={family} />
              </nav>
            )}
            <div className="console-status">
              {connected && <Gamepad2 size={22} aria-label="Controller connected" />}
              {(settings?.consoleClock ?? true) && <Clock />}
              <button className="console-exit" onClick={exit} aria-label="Exit console mode" title="Exit console mode">
                <X size={20} />
              </button>
            </div>
          </motion.header>

          {openedGame ? (
            <GameScreen
              key={openedGame.key}
              game={openedGame}
              focusSaves={opened!.saves}
              family={family}
              handler={handler}
              back={() => {
                fx('back');
                setOpened(null);
              }}
              openMenu={openMenu}
              paused={menu}
            />
          ) : tab === 'stats' ? (
            <ConsoleStats family={family} handler={handler} switchTab={switchTab} openMenu={openMenu} exit={exit} paused={menu} />
          ) : (
            <Home
              tab={tab}
              row={row}
              grid={grid}
              focus={{ ...focus, row: rowAt, grid: gridAt }}
              setFocus={setFocus}
              game={game}
              family={family}
              handler={handler}
              open={open}
              switchTab={switchTab}
              openMenu={openMenu}
              exit={exit}
              paused={menu}
            />
          )}
        </>
      )}

      <AnimatePresence>{menu && <ConsoleMenu family={family} handler={handler} close={closeMenu} exit={exit} />}</AnimatePresence>
    </motion.div>
  );
}

function Clock() {
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    const t = window.setInterval(() => setNow(new Date()), 10_000);
    return () => window.clearInterval(t);
  }, []);
  return <time className="console-clock">{now.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}</time>;
}

function Hints({ hints, family }: { hints: Hint[]; family: Family }) {
  return (
    <footer className="console-hints">
      {hints.map((h) => (
        <button key={h.action + h.label} className="console-hint" onClick={h.run} tabIndex={-1}>
          <Glyph action={h.action} family={family} />
          <span>{h.label}</span>
        </button>
      ))}
    </footer>
  );
}

interface HomeProps {
  tab: ConsoleTab;
  row: GameView[];
  grid: GameView[];
  focus: Focus;
  setFocus(f: Focus): void;
  game: GameView | null;
  family: Family;
  handler: HandlerRef;
  open(key: string, saves?: boolean): void;
  switchTab(delta: number): void;
  openMenu(): void;
  exit(): void;
  paused: boolean;
}

/** Home: the focused game's logo and name over its art, the tab's covers in a row, and below, every game. */
function Home({ tab, row, grid, focus, setFocus, game, family, handler, open, switchTab, openMenu, exit, paused }: HomeProps) {
  const { fx } = useConsole();
  const reduced = useReducedMotion() ?? false;
  const play = usePlay(game);
  const resume = useResume(game);
  const playable = game !== null && canPlay(game);
  const scroller = useRef<HTMLDivElement>(null);
  const pointed = useRef(false);
  const gridEl = useRef<HTMLUListElement>(null);
  const [cols, setCols] = useState(6);

  // As many columns as fit (measured again when the grid appears or the window changes).
  const hasGrid = grid.length > 0;
  useLayoutEffect(() => {
    const el = gridEl.current;
    if (!el) return;
    const measure = () => setCols(Math.max(1, Math.floor((el.clientWidth + GRID_GAP) / (GRID_TILE + GRID_GAP))));
    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  }, [hasGrid]);

  // Down into the grid brings the focused cover to the middle; back up returns to the top.
  // Only Home scrolls: the rest of the console stays put.
  useEffect(() => {
    const sc = scroller.current;
    if (!sc) return;
    const behavior = reduced ? 'auto' : 'smooth';
    const el = gridEl.current?.children[focus.grid] as HTMLElement | undefined;
    let top = 0;
    if (focus.zone === 'grid' && el) {
      const r = el.getBoundingClientRect();
      top = Math.max(0, sc.scrollTop + (r.top - sc.getBoundingClientRect().top) - (sc.clientHeight - r.height) / 2);
    }
    // Nothing returned: newer browsers give back a promise, which isn't a clean-up.
    pointed.current = false;
    sc.scrollTo({ top, behavior });
  }, [focus.zone, focus.grid, reduced]);

  const move = (next: Focus, same: boolean) => {
    fx(same ? 'edge' : 'move');
    if (!same) setFocus(next);
  };

  if (!paused) {
    handler.current = (a, from) => {
      if (focus.zone === 'row' && (a === 'left' || a === 'right')) {
        const i = nextIndex(focus.row, a === 'left' ? -1 : 1, row.length);
        move({ ...focus, row: i }, i === focus.row);
      } else if (focus.zone === 'row' && a === 'down') {
        move({ ...focus, zone: 'grid' }, grid.length === 0);
      } else if (focus.zone === 'row' && a === 'up') {
        fx('edge');
      } else if (focus.zone === 'grid' && (a === 'left' || a === 'right' || a === 'up' || a === 'down')) {
        const i = gridMove(focus.grid, a, cols, grid.length);
        if (i === 'out') move({ ...focus, zone: 'row' }, false);
        else move({ ...focus, grid: i }, i === focus.grid);
      } else if (a === 'lb' || a === 'rb') switchTab(a === 'lb' ? -1 : 1);
      else if (a === 'a' && game) open(game.key);
      else if (a === 'y' && game?.running) {
        fx('select');
        resume.run();
      } else if (a === 'y' && game && game.saveCount > 1) open(game.key, true);
      else if (a === 'y') fx('edge');
      else if (a === 'x' && playable && !play.busy && !play.waiting) {
        fx('select');
        play.run();
      } else if (a === 'x' && game) fx('error');
      else if (a === 'menu') openMenu();
      // Esc leaves from the keyboard; the controller's B does nothing here, like a console's home.
      else if (a === 'b' && from === 'keyboard') exit();
    };
  }

  // The selected cover stays second from the left once the row scrolls.
  const shift = Math.max(0, focus.row - 1) * (TILE + GAP);
  const hints: Hint[] = [
    ...(game ? [{ action: 'a' as const, label: 'Open', run: () => open(game.key) }] : []),
    ...(playable ? [{ action: 'x' as const, label: game!.running ? 'Stop' : 'Play', run: play.run }] : []),
    ...(game?.running
      ? [{ action: 'y' as const, label: 'Resume', run: resume.run }]
      : game && game.saveCount > 1
        ? [{ action: 'y' as const, label: 'Switch save', run: () => open(game.key, true) }]
        : []),
    { action: 'menu', label: 'Menu', run: openMenu },
  ];
  const tabLabel = TABS.find((t) => t.value === tab)!.label;

  return (
    <>
      <div
        className="console-home-scroll"
        ref={scroller}
        onPointerMove={(e) => {
          if (e.movementX || e.movementY) pointed.current = true;
        }}
      >
        <section className="console-home">
          <AnimatePresence mode="wait" initial={false}>
            {game ? (
              <motion.div
                key={game.key}
                className={`console-info${focus.zone === 'grid' ? ' is-dim' : ''}`}
                initial={{ opacity: 0, y: 8 }}
                animate={{ opacity: 1, y: 0, transition: fade }}
                exit={{ opacity: 0, transition: { duration: dur.fast } }}
              >
                <GameLogo game={game} className="console-game-logo" />
                <h1 className="console-title">{game.title}</h1>
                <p className="console-meta">
                  {game.running ? <span className="console-live">Playing now</span> : <span>{storeName(game.store)}</span>}
                  <span>
                    {game.saveCount > 1 ? 'Save ' : ''}
                    <b>{game.activeSave}</b>
                  </span>
                  <span>{game.lastPlayed ? `Played ${formatRelative(game.lastPlayed)}` : statusLine(game)}</span>
                </p>
              </motion.div>
            ) : (
              <p className="console-empty">
                {tab === 'recent'
                  ? 'Games you play or save show up here.'
                  : tab === 'favorites'
                    ? 'Open a game and press Y to make it a favorite.'
                    : 'No games here yet.'}
              </p>
            )}
          </AnimatePresence>

          <div className="console-row-wrap">
            <motion.ul className="console-row" animate={{ x: -shift }} transition={{ duration: dur.slow, ease }} role="listbox" aria-label={tabLabel}>
              {row.map((g, i) => (
                <motion.li
                  key={g.key}
                  role="option"
                  aria-selected={focus.zone === 'row' && i === focus.row}
                  initial={{ opacity: 0, y: reduced ? 0 : 24 }}
                  animate={{ opacity: 1, y: 0, transition: { ...fade, delay: reduced ? 0 : Math.min(i, 7) * 0.035 } }}
                >
                  <button
                    className={`console-tile${focus.zone === 'row' && i === focus.row ? ' is-selected' : ''}`}
                    tabIndex={-1}
                    onMouseEnter={() => pointed.current && setFocus({ ...focus, zone: 'row', row: i })}
                    onClick={() => (focus.zone === 'row' && i === focus.row ? open(g.key) : setFocus({ ...focus, zone: 'row', row: i }))}
                  >
                    <Cover game={g} eager={Math.abs(i - focus.row) < 8} />
                    {g.running && <span className="console-tile-live">Playing</span>}
                  </button>
                </motion.li>
              ))}
            </motion.ul>
          </div>
        </section>

        {grid.length > 0 && (
          <section className="console-library" aria-label="All games, A to Z">
            <h2 className="console-library-title">
              All games
              <span>
                {grid.length} {grid.length === 1 ? 'game' : 'games'} · A to Z
              </span>
            </h2>
            <ul
              className="console-grid"
              ref={gridEl}
              role="listbox"
              aria-label="All games, A to Z"
              style={{ gridTemplateColumns: `repeat(${cols}, ${GRID_TILE}px)` }}
            >
              {grid.map((g, i) => {
                const on = focus.zone === 'grid' && i === focus.grid;
                return (
                  <li key={g.key} role="option" aria-selected={on}>
                    <button
                      className={`console-tile is-small${on ? ' is-selected' : ''}`}
                      tabIndex={-1}
                      onMouseEnter={() => pointed.current && setFocus({ ...focus, zone: 'grid', grid: i })}
                      onClick={() => (on ? open(g.key) : setFocus({ ...focus, zone: 'grid', grid: i }))}
                    >
                      <Cover game={g} />
                      {g.running && <span className="console-tile-live">Playing</span>}
                    </button>
                  </li>
                );
              })}
            </ul>
          </section>
        )}
      </div>
      <Hints hints={hints} family={family} />
      {play.picker}
    </>
  );
}

interface GameScreenProps {
  game: GameView;
  /** Opened to switch saves: focus starts on the first save not in use. */
  focusSaves: boolean;
  family: Family;
  handler: HandlerRef;
  back(): void;
  openMenu(): void;
  paused: boolean;
}

function GameScreen({ game, focusSaves, family, handler, back, openMenu, paused }: GameScreenProps) {
  const { fx } = useConsole();
  const play = usePlay(game);
  const resume = useResume(game);
  const { saves, reload } = useSaves(game.key);
  const { askSwitch, switching } = useSwitchSave(game, saves, reload);
  const fav = useFavorite(game);
  const playable = canPlay(game);
  // Focus: Resume and Play/Stop side by side (when there are), then each save.
  const buttons: ('resume' | 'play')[] = [...(game.running ? ['resume' as const] : []), ...(playable ? ['play' as const] : [])];
  const items: ('resume' | 'play' | SaveView)[] = [...buttons, ...(saves ?? [])];
  const [focus, setFocus] = useState(0);
  const at = Math.min(focus, Math.max(0, items.length - 1));

  // Opened with Y: start on a save to switch to, once they've loaded.
  const placed = useRef(!focusSaves);
  useEffect(() => {
    if (placed.current || !saves) return;
    placed.current = true;
    const i = saves.findIndex((s) => !s.active);
    if (i >= 0) setFocus(i + buttons.length);
  }, [saves, buttons.length]);

  // The save in use changed: switched.
  const active = useRef(game.activeSave);
  useEffect(() => {
    if (active.current !== game.activeSave) fx('switch');
    active.current = game.activeSave;
  }, [game.activeSave, fx]);

  const choose = (item: 'resume' | 'play' | SaveView | undefined) => {
    if (item === 'resume') {
      fx('select');
      resume.run();
    } else if (item === 'play') {
      if (!play.busy && !play.waiting) {
        fx('select');
        play.run();
      }
    } else if (item && !item.active && !switching && !game.running) {
      fx('select');
      askSwitch(item);
    } else if (item && !item.active) fx('error');
  };

  if (!paused) {
    handler.current = (a) => {
      const inButtons = at < buttons.length;
      if (a === 'left' || a === 'right') {
        const next = inButtons ? nextIndex(at, a === 'left' ? -1 : 1, buttons.length) : at;
        fx(next === at ? 'edge' : 'move');
        setFocus(next);
      } else if (a === 'up' || a === 'down') {
        const next =
          a === 'down'
            ? inButtons
              ? Math.min(buttons.length, items.length - 1)
              : nextIndex(at, 1, items.length)
            : inButtons
              ? at
              : at === buttons.length
                ? 0
                : at - 1;
        fx(next === at ? 'edge' : 'move');
        setFocus(next);
      } else if (a === 'a') choose(items[at]);
      else if (a === 'x' && playable) choose('play');
      else if (a === 'y') {
        fx('toggle');
        fav.toggle();
      } else if (a === 'b') back();
      else if (a === 'menu') openMenu();
    };
  }

  const current = items[at];
  const hints: Hint[] = [
    ...(current === 'resume'
      ? [{ action: 'a' as const, label: 'Resume', run: () => choose('resume') }]
      : current === 'play'
      ? [{ action: 'a' as const, label: play.label, run: () => choose('play') }]
      : current && !current.active && !game.running
        ? [{ action: 'a' as const, label: 'Switch to this save', run: () => choose(current) }]
        : []),
    { action: 'y', label: fav.on ? 'Unfavorite' : 'Favorite', run: fav.toggle },
    { action: 'b', label: 'Back', run: back },
    { action: 'menu', label: 'Menu', run: openMenu },
  ];

  return (
    <>
      <motion.section className="console-game" initial={{ opacity: 0, y: 12 }} animate={{ opacity: 1, y: 0, transition: fade }}>
        <div className="console-game-cover">
          <Cover game={game} eager />
        </div>
        <div className="console-game-body">
          <GameLogo game={game} className="console-game-logo" />
          <h1 className="console-title">{game.title}</h1>
          <p className="console-meta">
            {game.running ? <span className="console-live">Playing now</span> : <span>{storeName(game.store)}</span>}
            {fav.on && (
              <span className="console-fav">
                <Star size={16} fill="currentColor" aria-hidden="true" /> Favorite
              </span>
            )}
            {game.playtimeSecs > 0 && <span>{formatPlaytime(game.playtimeSecs)} played</span>}
            <span>{statusLine(game)}</span>
          </p>
          {buttons.length > 0 && (
            <div className="console-actions">
              {buttons.map((b, i) =>
                b === 'resume' ? (
                  <button
                    key={b}
                    className={`console-play${at === i ? ' is-focused' : ''}`}
                    onMouseEnter={() => setFocus(i)}
                    onClick={() => choose('resume')}
                    disabled={resume.busy}
                    tabIndex={-1}
                  >
                    Resume
                  </button>
                ) : (
                  <button
                    key={b}
                    className={`console-play${at === i ? ' is-focused' : ''}${game.running ? ' is-stop' : ''}`}
                    onMouseEnter={() => setFocus(i)}
                    onClick={() => choose('play')}
                    disabled={play.waiting}
                    tabIndex={-1}
                  >
                    {play.busy ? '…' : play.label}
                  </button>
                ),
              )}
            </div>
          )}
          <h2 className="console-saves-title">Saves</h2>
          <ul className="console-saves">
            {saves === null && <li className="console-save is-loading" />}
            {(saves ?? []).map((s, i) => {
              const n = i + buttons.length;
              return (
                <li key={s.id}>
                  <button
                    className={`console-save${n === at ? ' is-focused' : ''}${s.active ? ' is-active' : ''}`}
                    onMouseEnter={() => setFocus(n)}
                    onClick={() => choose(s)}
                    tabIndex={-1}
                  >
                    <span className="console-save-name">
                      {s.name}
                      {s.active && <span className="console-save-tag">Playing now</span>}
                      {switching === s.id && <span className="console-save-tag">Switching…</span>}
                    </span>
                    <span className="console-save-meta">{saveMeta(s)}</span>
                  </button>
                </li>
              );
            })}
          </ul>
          {(saves?.length ?? 0) === 1 && <p className="console-note">Add another save from the desktop to switch between them here.</p>}
          {game.running && (saves?.length ?? 0) > 1 && <p className="console-note">Stop the game to switch saves.</p>}
        </div>
      </motion.section>
      <Hints hints={hints} family={family} />
      {play.picker}
    </>
  );
}
