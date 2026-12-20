import { useEffect, useMemo, useRef, useState } from 'react';
import { AnimatePresence, motion } from 'motion/react';
import { Gamepad2, X } from 'lucide-react';
import type { GameView, SaveView } from '../../api';
import { useApp } from '../../app/store';
import { Banner } from '../../components/Banner';
import { Cover } from '../../components/Cover';
import { GameLogo } from '../../components/GameLogo';
import { formatRelative, statusLine, storeName } from '../../lib/format';
import { dur, ease } from '../../lib/motion';
import { saveMeta } from '../../lib/saves';
import { canPlay } from '../play/play';
import { usePlay } from '../play/PlayButton';
import { useSaves } from '../saves/useSaves';
import { useSwitchSave } from '../saves/useSwitchSave';
import logo from '../../assets/logo-mark.svg';
import { nextIndex, nextTab, TABS, tabGames, type Action, type ConsoleTab, type Family } from './navigation';
import { Glyph } from './Glyph';
import { useConsoleInput } from './useConsoleInput';

type Handler = (a: Action, from: Family) => void;
type Hint = { action: Action; label: string; run?: () => void };

const TILE = 176;
const GAP = 20;
const fade = { duration: dur.slow, ease };

/** Console mode: the library full screen, for a controller, in the style of a console's home. */
export function ConsoleMode() {
  const { consoleMode, setConsoleMode, api } = useApp();

  // Full screen while it's open.
  useEffect(() => {
    if (!consoleMode) return;
    api.window.setFullscreen(true);
    return () => api.window.setFullscreen(false);
  }, [consoleMode, api]);

  return <AnimatePresence>{consoleMode && <ConsoleShell exit={() => setConsoleMode(false)} />}</AnimatePresence>;
}

function ConsoleShell({ exit }: { exit(): void }) {
  const { lib } = useApp();
  const games = useMemo(() => lib?.games ?? [], [lib]);
  const [tab, setTab] = useState<ConsoleTab>(() => (tabGames(games, 'recent').length > 0 ? 'recent' : 'all'));
  const list = useMemo(() => tabGames(games, tab), [games, tab]);
  const [index, setIndex] = useState(0);
  const [openKey, setOpenKey] = useState<string | null>(null);
  const [menu, setMenu] = useState(false);
  const game = list[Math.min(index, list.length - 1)] ?? null;
  const opened = openKey ? (games.find((g) => g.key === openKey) ?? null) : null;

  // The screen in front handles the controller.
  const handler = useRef<Handler>(() => {});
  const { family, connected } = useConsoleInput((a, from) => handler.current(a, from));

  const switchTab = (delta: number) => {
    setTab((t) => nextTab(t, delta));
    setIndex(0);
  };

  return (
    <motion.div
      className="console"
      role="dialog"
      aria-modal="true"
      aria-label="Console mode"
      initial={{ opacity: 0, scale: 1.02 }}
      animate={{ opacity: 1, scale: 1, transition: fade }}
      exit={{ opacity: 0, scale: 1.02, transition: { duration: dur.med, ease } }}
    >
      <div className="console-bg" aria-hidden="true">
        <AnimatePresence initial={false}>
          {(opened ?? game) && (
            <motion.div
              key={(opened ?? game)!.key}
              className="console-bg-image"
              initial={{ opacity: 0 }}
              animate={{ opacity: 1, transition: fade }}
              exit={{ opacity: 0, transition: fade }}
            >
              <Banner game={(opened ?? game)!} />
            </motion.div>
          )}
        </AnimatePresence>
      </div>

      <header className="console-top">
        <img className="console-logo" src={logo} alt="" width={46} height={46} draggable={false} />
        {!opened && (
          <nav className="console-tabs" aria-label="Games">
            <Glyph action="lb" family={family} />
            {TABS.map((t) => (
              <button
                key={t.value}
                className={`console-tab${t.value === tab ? ' is-active' : ''}`}
                aria-pressed={t.value === tab}
                onClick={() => {
                  setTab(t.value);
                  setIndex(0);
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
          <Clock />
          <button className="console-exit" onClick={exit} aria-label="Exit console mode" title="Exit console mode">
            <X size={20} />
          </button>
        </div>
      </header>

      {opened ? (
        <GameScreen
          key={opened.key}
          game={opened}
          family={family}
          handler={handler}
          back={() => setOpenKey(null)}
          openMenu={() => setMenu(true)}
          paused={menu}
        />
      ) : (
        <Home
          list={list}
          index={Math.min(index, Math.max(0, list.length - 1))}
          setIndex={setIndex}
          family={family}
          handler={handler}
          open={(key) => setOpenKey(key)}
          switchTab={switchTab}
          openMenu={() => setMenu(true)}
          exit={exit}
          paused={menu}
          empty={tab === 'recent' ? 'Games you play or save show up here.' : 'No games here yet.'}
        />
      )}

      <AnimatePresence>{menu && <Menu family={family} handler={handler} close={() => setMenu(false)} exit={exit} />}</AnimatePresence>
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
  list: GameView[];
  index: number;
  setIndex(i: number): void;
  family: Family;
  handler: React.MutableRefObject<Handler>;
  open(key: string): void;
  switchTab(delta: number): void;
  openMenu(): void;
  exit(): void;
  paused: boolean;
  empty: string;
}

function Home({ list, index, setIndex, family, handler, open, switchTab, openMenu, exit, paused, empty }: HomeProps) {
  const game = list[index] ?? null;
  const play = usePlay(game);
  const playable = game !== null && canPlay(game);

  if (!paused) {
    handler.current = (a, from) => {
      if (a === 'left' || a === 'right') setIndex(nextIndex(index, a === 'left' ? -1 : 1, list.length));
      else if (a === 'lb' || a === 'rb') switchTab(a === 'lb' ? -1 : 1);
      else if (a === 'a' && game) open(game.key);
      else if (a === 'x' && playable && !play.busy && !play.waiting) play.run();
      else if (a === 'menu') openMenu();
      // Esc leaves from the keyboard; the controller's B does nothing here, like a console's home.
      else if (a === 'b' && from === 'keyboard') exit();
    };
  }

  // The selected cover stays second from the left once the row scrolls.
  const shift = Math.max(0, index - 1) * (TILE + GAP);
  const hints: Hint[] = [
    ...(game ? [{ action: 'a' as const, label: 'Open', run: () => open(game.key) }] : []),
    ...(playable ? [{ action: 'x' as const, label: game!.running ? 'Stop' : 'Play', run: play.run }] : []),
    { action: 'menu', label: 'Menu', run: openMenu },
  ];

  return (
    <>
      <section className="console-home">
        <AnimatePresence mode="wait" initial={false}>
          {game ? (
            <motion.div
              key={game.key}
              className="console-info"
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
            <p className="console-empty">{empty}</p>
          )}
        </AnimatePresence>

        <div className="console-row-wrap">
          <motion.ul className="console-row" animate={{ x: -shift }} transition={{ duration: dur.slow, ease }} role="listbox" aria-label="Games">
            {list.map((g, i) => (
              <li key={g.key} role="option" aria-selected={i === index}>
                <button
                  className={`console-tile${i === index ? ' is-selected' : ''}`}
                  tabIndex={-1}
                  onMouseEnter={() => setIndex(i)}
                  onClick={() => (i === index ? open(g.key) : setIndex(i))}
                >
                  <Cover game={g} eager={Math.abs(i - index) < 8} />
                  {g.running && <span className="console-tile-live">Playing</span>}
                </button>
              </li>
            ))}
          </motion.ul>
        </div>
      </section>
      <Hints hints={hints} family={family} />
      {play.picker}
    </>
  );
}

interface GameScreenProps {
  game: GameView;
  family: Family;
  handler: React.MutableRefObject<Handler>;
  back(): void;
  openMenu(): void;
  paused: boolean;
}

function GameScreen({ game, family, handler, back, openMenu, paused }: GameScreenProps) {
  const play = usePlay(game);
  const { saves, reload } = useSaves(game.key);
  const { askSwitch, switching } = useSwitchSave(game, saves, reload);
  const playable = canPlay(game);
  // Focus: the Play button (when there is one), then each save.
  const items: ('play' | SaveView)[] = [...(playable ? ['play' as const] : []), ...(saves ?? [])];
  const [focus, setFocus] = useState(0);
  const at = Math.min(focus, Math.max(0, items.length - 1));

  const choose = (item: 'play' | SaveView | undefined) => {
    if (item === 'play') {
      if (!play.busy && !play.waiting) play.run();
    } else if (item && !item.active && !switching && !game.running) askSwitch(item);
  };

  if (!paused) {
    handler.current = (a) => {
      if (a === 'up' || a === 'down') setFocus(nextIndex(at, a === 'up' ? -1 : 1, items.length));
      else if (a === 'a') choose(items[at]);
      else if (a === 'x' && playable) choose('play');
      else if (a === 'b') back();
      else if (a === 'menu') openMenu();
    };
  }

  const current = items[at];
  const hints: Hint[] = [
    ...(current === 'play'
      ? [{ action: 'a' as const, label: play.label, run: () => choose('play') }]
      : current && !current.active && !game.running
        ? [{ action: 'a' as const, label: 'Switch to this save', run: () => choose(current) }]
        : []),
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
          <p className="console-meta">
            {game.running ? <span className="console-live">Playing now</span> : <span>{storeName(game.store)}</span>}
            <span>{statusLine(game)}</span>
          </p>
          <h1 className="console-title">{game.title}</h1>
          {playable && (
            <button
              className={`console-play${at === 0 ? ' is-focused' : ''}${game.running ? ' is-stop' : ''}`}
              onMouseEnter={() => setFocus(0)}
              onClick={() => choose('play')}
              disabled={play.waiting}
              tabIndex={-1}
            >
              {play.busy ? '…' : play.label}
            </button>
          )}
          <h2 className="console-saves-title">Saves</h2>
          <ul className="console-saves">
            {saves === null && <li className="console-save is-loading" />}
            {(saves ?? []).map((s, i) => {
              const n = i + (playable ? 1 : 0);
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
          {game.running && (saves?.length ?? 0) > 1 && <p className="console-note">Stop the game to switch saves.</p>}
        </div>
      </motion.section>
      <Hints hints={hints} family={family} />
      {play.picker}
    </>
  );
}

function Menu({ family, handler, close, exit }: { family: Family; handler: React.MutableRefObject<Handler>; close(): void; exit(): void }) {
  const items = [
    { label: 'Resume', run: close },
    { label: 'Exit console mode', run: exit },
  ];
  const [focus, setFocus] = useState(0);
  handler.current = (a) => {
    if (a === 'up' || a === 'down') setFocus((f) => nextIndex(f, a === 'up' ? -1 : 1, items.length));
    else if (a === 'a') items[focus].run();
    else if (a === 'b' || a === 'menu') close();
  };
  return (
    <motion.div
      className="console-menu-backdrop"
      initial={{ opacity: 0 }}
      animate={{ opacity: 1, transition: fade }}
      exit={{ opacity: 0, transition: fade }}
      onClick={close}
    >
      <motion.div
        className="console-menu"
        role="menu"
        initial={{ opacity: 0, scale: 0.96 }}
        animate={{ opacity: 1, scale: 1, transition: fade }}
        exit={{ opacity: 0, scale: 0.98, transition: { duration: dur.fast } }}
        onClick={(e) => e.stopPropagation()}
      >
        {items.map((it, i) => (
          <button
            key={it.label}
            role="menuitem"
            className={`console-menu-item${i === focus ? ' is-focused' : ''}`}
            onMouseEnter={() => setFocus(i)}
            onClick={it.run}
            tabIndex={-1}
          >
            {it.label}
          </button>
        ))}
        <div className="console-menu-hints">
          <Glyph action="a" family={family} /> Select <Glyph action="b" family={family} /> Close
        </div>
      </motion.div>
    </motion.div>
  );
}
