import { memo, useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { AnimatePresence, motion, useReducedMotion } from 'motion/react';
import type { GameView } from '../../api';
import { useApp } from '../../app/store';
import { GameLogo } from '../../components/GameLogo';
import { formatRelative, plural, statusLine, storeName } from '../../lib/format';
import { dur, ease } from '../../lib/motion';
import { canPlay } from '../play/play';
import { usePlay } from '../play/PlayButton';
import { useResume } from '../play/useResume';
import { ConsoleStats } from './ConsoleStats';
import { Glyph } from './Glyph';
import { Hints } from './Hints';
import { useConsole } from './consoleContext';
import { gridGames, gridMove, letterJump, letterOf, nextIndex, nextTab, rowGames, TABS, tabGames, type ConsoleTab } from './navigation';
import { Tile } from './Tile';
import { TopBar, type TopButton } from './TopBar';

/** A place in a list of games: the game itself, and where it was in case it leaves the list. */
type Spot = { key: string | null; at: number };
type Focus = { zone: 'top' | 'row' | 'grid'; row: Spot; grid: Spot; top: number };

const FIRST: Spot = { key: null, at: 0 };
const START: Focus = { zone: 'row', row: FIRST, grid: FIRST, top: 0 };
const TOP: TopButton[] = ['search', 'notices'];
/** Rows the right stick jumps over. */
const PAGE = 3;

const find = (list: GameView[], spot: Spot) => {
  const i = spot.key ? list.findIndex((g) => g.key === spot.key) : -1;
  return i >= 0 ? i : Math.max(0, Math.min(spot.at, list.length - 1));
};
const spotOf = (list: GameView[], at: number): Spot => ({ key: list[at]?.key ?? null, at });
const columns = (grid: HTMLElement | null) => (grid ? getComputedStyle(grid).gridTemplateColumns.split(' ').length : 1);

interface Props {
  /** Nothing lies on top of it. It stays where it is while something does. */
  front: boolean;
  /** The focused game changed: its art fills the background. */
  onGame(key: string | null): void;
  connected: boolean;
}

/** Home: the focused game's logo and name over its art, the tab's covers in a row, and below, every game. */
export const Home = memo(function Home({ front, onGame, connected }: Props) {
  const { lib, api, coverVersions } = useApp();
  const { fx, handler, layer, open, openMenu, exit, family, starting } = useConsole();
  const reduced = useReducedMotion() ?? false;
  const games = useMemo(() => lib?.games ?? [], [lib]);
  const [tab, setTab] = useState<ConsoleTab>(() => (tabGames(games, 'recent').length > 0 ? 'recent' : 'installed'));
  const row = useMemo(() => rowGames(tabGames(games, tab)), [games, tab]);
  const grid = useMemo(() => gridGames(games), [games]);
  const [focus, setFocus] = useState<Focus>(START);
  const rowAt = find(row, focus.row);
  const gridAt = find(grid, focus.grid);
  const game = (tab === 'stats' ? null : focus.zone === 'grid' ? grid[gridAt] : row[rowAt]) ?? null;
  const key = game?.key ?? null;
  useEffect(() => onGame(key), [key, onGame]);

  // The logos of the row, and the art next to the focused game, are there before they are needed.
  useEffect(() => {
    row.forEach((g) => (new Image().src = api.logoUrl(g.key, coverVersions[g.key])));
  }, [row, api, coverVersions]);
  useEffect(() => {
    for (const g of [row[rowAt - 1], row[rowAt + 1]]) if (g) new Image().src = api.bannerUrl(g.key, coverVersions[g.key]);
  }, [row, rowAt, api, coverVersions]);

  const play = usePlay(game, () => game && starting(game.key));
  const resume = useResume(game);
  const playable = game !== null && canPlay(game);
  const scroller = useRef<HTMLDivElement>(null);
  const gridEl = useRef<HTMLUListElement>(null);

  // Down into the grid shows it from its heading, then keeps the focused row in the middle; back up returns to the top.
  // Only for the controller and the keyboard: under the mouse, covers stay where they are.
  const byMouse = useRef(false);
  useEffect(() => {
    if (byMouse.current) {
      byMouse.current = false;
      return;
    }
    const sc = scroller.current;
    const el = gridEl.current?.children[gridAt] as HTMLElement | undefined;
    if (!sc) return;
    let top = 0;
    if (focus.zone === 'grid' && el) {
      const start = sc.scrollTop - sc.getBoundingClientRect().top;
      const r = el.getBoundingClientRect();
      const library = gridEl.current!.parentElement!.getBoundingClientRect();
      top = start + Math.max(library.top, r.top - (sc.clientHeight - r.height) / 2);
    }
    sc.scrollTo({ top, behavior: reduced ? 'auto' : 'smooth' });
  }, [focus.zone, rowAt, gridAt, reduced]);

  // The letter jumped to, for a moment.
  const [letter, setLetter] = useState<{ text: string; n: number } | null>(null);
  useEffect(() => {
    if (!letter) return;
    const t = window.setTimeout(() => setLetter(null), 700);
    return () => window.clearTimeout(t);
  }, [letter]);

  const toRow = (at: number) => setFocus((f) => ({ ...f, zone: 'row', row: spotOf(row, at) }));
  const toGrid = (at: number) => setFocus((f) => ({ ...f, zone: 'grid', grid: spotOf(grid, at) }));
  const step = (from: number, to: number, go: (at: number) => void) => {
    fx(from === to ? 'edge' : 'move');
    if (from !== to) go(to);
  };
  const jump = (delta: 1 | -1) => {
    const to = letterJump(grid, gridAt, delta);
    step(gridAt, to, toGrid);
    if (to !== gridAt) setLetter((l) => ({ text: letterOf(grid[to].title), n: (l?.n ?? 0) + 1 }));
  };
  const page = (delta: 1 | -1) => {
    const by = columns(gridEl.current) * PAGE;
    const to = gridAt + by * delta;
    if (to >= 0) return step(gridAt, Math.min(to, grid.length - 1), toGrid);
    fx('move');
    toRow(rowAt);
  };
  const showTab = (t: ConsoleTab) => {
    fx('tab');
    setTab(t);
    setFocus(START);
  };
  const openGame = (saves = false) => game && open({ id: 'game', key: game.key, saves });
  const runPlay = () => {
    if (!playable || play.busy || play.waiting) return fx('error');
    fx('select');
    play.run();
  };

  if (front && layer === 'screen') {
    handler.current = (a, from) => {
      if (a === 'lb' || a === 'rb') return showTab(nextTab(tab, a === 'lb' ? -1 : 1));
      if (a === 'menu') return openMenu();
      if (a === 'view') return open({ id: 'search' });
      // Esc leaves from the keyboard; the controller's B only goes back up, like a console's home.
      if (a === 'b') {
        if (focus.zone !== 'row') {
          fx('back');
          return toRow(rowAt);
        }
        return from === 'keyboard' ? exit() : fx('edge');
      }
      if (focus.zone === 'top') {
        if (a === 'left' || a === 'right') step(focus.top, nextIndex(focus.top, a === 'left' ? -1 : 1, TOP.length), (top) => setFocus({ ...focus, top }));
        else if (a === 'down') (fx('move'), toRow(rowAt));
        else if (a === 'a') open({ id: TOP[focus.top] });
        else fx('edge');
        return;
      }
      if (a === 'up' && focus.zone === 'row') return (fx('move'), setFocus({ ...focus, zone: 'top', top: 0 }));
      if (tab === 'stats') return fx('edge');
      if (a === 'a') return game ? openGame() : fx('edge');
      if (a === 'x') return game ? runPlay() : fx('edge');
      if (a === 'y') {
        if (!game) return fx('edge');
        if (!game.running) return openGame(true);
        fx('select');
        resume.run();
        return;
      }
      if (focus.zone === 'row') {
        if (a === 'left' || a === 'right') step(rowAt, nextIndex(rowAt, a === 'left' ? -1 : 1, row.length), toRow);
        else if ((a === 'down' || a === 'pagedown') && grid.length > 0) (fx('move'), toGrid(gridAt));
        else fx('edge');
      } else if (a === 'lt' || a === 'rt') jump(a === 'lt' ? -1 : 1);
      else if (a === 'pageup' || a === 'pagedown') page(a === 'pageup' ? -1 : 1);
      else if (a === 'left' || a === 'right' || a === 'up' || a === 'down') {
        const to = gridMove(gridAt, a, columns(gridEl.current), grid.length);
        if (to === 'out') (fx('move'), toRow(rowAt));
        else step(gridAt, to, toGrid);
      }
    };
  }

  // The same functions every time, so only the covers that changed are drawn again.
  const latest = useRef({ toRow, toGrid, openGame, focus, rowAt, gridAt });
  latest.current = { toRow, toGrid, openGame, focus, rowAt, gridAt };
  const pointRow = useCallback((at: number) => ((byMouse.current = true), latest.current.toRow(at)), []);
  const pointGrid = useCallback((at: number) => ((byMouse.current = true), latest.current.toGrid(at)), []);
  const pressRow = useCallback((at: number) => {
    const l = latest.current;
    if (l.focus.zone === 'row' && at === l.rowAt) l.openGame();
    else l.toRow(at);
  }, []);
  const pressGrid = useCallback((at: number) => {
    const l = latest.current;
    if (l.focus.zone === 'grid' && at === l.gridAt) l.openGame();
    else l.toGrid(at);
  }, []);

  return (
    <div className={`console-screen console-home${front ? '' : ' is-behind'}`} inert={!front}>
      <TopBar connected={connected} focus={focus.zone === 'top' ? TOP[focus.top] : null}>
        <nav className="console-tabs" aria-label="Games">
          <Glyph action="lb" family={family} />
          {TABS.map((t) => (
            <button
              key={t.value}
              className={`console-tab${t.value === tab ? ' is-active' : ''}`}
              aria-pressed={t.value === tab}
              onClick={() => t.value !== tab && showTab(t.value)}
              tabIndex={-1}
            >
              {t.label}
            </button>
          ))}
          <Glyph action="rb" family={family} />
        </nav>
      </TopBar>

      {tab === 'stats' ? (
        <ConsoleStats />
      ) : (
        <div className="console-scroll" ref={scroller}>
          <section className="console-first">
            <div className={`console-info${focus.zone === 'grid' ? ' is-dim' : ''}`}>
              <AnimatePresence mode="popLayout" initial={false}>
                {game ? (
                  <motion.div
                    key={game.key}
                    initial={{ opacity: 0 }}
                    animate={{ opacity: 1, transition: { duration: dur.slow, ease } }}
                    exit={{ opacity: 0, transition: { duration: dur.fast, ease } }}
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
                    {tab === 'favorites' ? (
                      <>
                        Open a game and press <Glyph action="y" family={family} /> to make it a favorite.
                      </>
                    ) : tab === 'recent' ? (
                      'Games you play or save show up here.'
                    ) : (
                      'No games here yet.'
                    )}
                  </p>
                )}
              </AnimatePresence>
            </div>
            {/* The focused cover stays second from the left once the row moves. */}
            <ul
              key={tab}
              className="console-row"
              style={{ '--at': Math.max(0, rowAt - 1) } as React.CSSProperties}
              role="listbox"
              aria-label={TABS.find((t) => t.value === tab)!.label}
            >
              {row.map((g, i) => (
                <Tile key={g.key} game={g} at={i} selected={focus.zone === 'row' && i === rowAt} eager onPoint={pointRow} onPress={pressRow} />
              ))}
            </ul>
          </section>

          {grid.length > 0 && (
            <section className="console-library">
              <h2 className="console-heading">
                All games <span>{plural(grid.length, 'game')}, A to Z</span>
              </h2>
              <ul className="console-grid" ref={gridEl} role="listbox" aria-label="All games, A to Z">
                {grid.map((g, i) => (
                  <Tile key={g.key} game={g} at={i} selected={focus.zone === 'grid' && i === gridAt} small onPoint={pointGrid} onPress={pressGrid} />
                ))}
              </ul>
            </section>
          )}
        </div>
      )}

      <AnimatePresence>
        {letter && (
          <motion.div
            key="letter"
            className="console-letter"
            aria-hidden="true"
            initial={{ opacity: 0 }}
            animate={{ opacity: 1, transition: { duration: dur.fast, ease } }}
            exit={{ opacity: 0, transition: { duration: dur.slow, ease } }}
          >
            {letter.text}
          </motion.div>
        )}
      </AnimatePresence>

      <Hints
        hints={[
          focus.zone === 'top'
            ? { action: 'a', label: 'Open', run: () => open({ id: TOP[focus.top] }) }
            : game && { action: 'a', label: 'Open', run: () => openGame() },
          game && playable && focus.zone !== 'top' && { action: 'x', label: game.running ? 'Stop' : 'Play', run: runPlay },
          game &&
            focus.zone !== 'top' &&
            (game.running ? { action: 'y', label: 'Resume', run: () => void resume.run() } : { action: 'y', label: 'Saves', run: () => openGame(true) }),
          focus.zone === 'grid' && { action: ['lt', 'rt'], label: 'Jump to a letter' },
          { action: 'view', label: 'Search', run: () => open({ id: 'search' }) },
          { action: 'menu', label: 'Menu', run: openMenu },
        ]}
      />
      {play.picker}
    </div>
  );
});
