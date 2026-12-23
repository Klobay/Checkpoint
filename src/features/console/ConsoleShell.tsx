import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { AnimatePresence, motion, useReducedMotion } from 'motion/react';
import type { Settings } from '../../api';
import { useApp } from '../../app/store';
import { Toasts } from '../../app/Toasts';
import { Banner } from '../../components/Banner';
import { FlagMark } from '../../components/FlagMark';
import { dur, ease } from '../../lib/motion';
import { AlertsScreen } from './AlertsScreen';
import { BackupsScreen } from './BackupsScreen';
import { ConsoleContext, type ConsoleContextValue, type Handler, type Layer, type Screen } from './consoleContext';
import { ConsoleMenu } from './ConsoleMenu';
import { GameScreen } from './GameScreen';
import { Glyph } from './Glyph';
import { Home } from './Home';
import { Idle, useIdle } from './Idle';
import { SearchScreen } from './SearchScreen';
import { SettingsScreen } from './SettingsScreen';
import { Starting } from './Starting';
import { TopBar } from './TopBar';
import type { Action, Family } from './navigation';
import type { Sound } from './sounds';
import { useConsoleInput } from './useConsoleInput';

interface Props {
  fx(sound: Sound): void;
  settings: Settings | null;
  saveSettings(next: Settings): void;
  exit(): void;
}

const HOME: Screen[] = [{ id: 'home' }];
const INTRO_MS = 520;

/** Console mode itself: the screens on top of each other, the menu, and who gets the controller. */
export function ConsoleShell({ fx, settings, saveSettings, exit }: Props) {
  const { lib, api, toast, toasts, dismissToast, consoleMode } = useApp();
  const reduced = useReducedMotion() ?? false;
  const games = useMemo(() => lib?.games ?? [], [lib]);
  const [stack, setStack] = useState<Screen[]>(HOME);
  const [menu, setMenu] = useState(false);
  const [startingKey, setStartingKey] = useState<string | null>(null);
  /** The game whose art fills the background: Home's focused one, or the one a screen is about. */
  const [homeKey, setHomeKey] = useState<string | null>(null);
  const [focused] = useState(() => new Map<string, string>());

  // The logo for a moment, then the console.
  const [intro, setIntro] = useState(!reduced);
  useEffect(() => {
    const t = window.setTimeout(() => setIntro(false), INTRO_MS);
    return () => window.clearTimeout(t);
  }, []);

  const top = stack[stack.length - 1];
  const layer: Layer = startingKey ? 'starting' : menu ? 'menu' : 'screen';

  const open = useCallback(
    (screen: Screen) => {
      fx('select');
      setMenu(false);
      setStack((s) => (s.length > 1 && s[s.length - 1].id === screen.id ? [...s.slice(0, -1), screen] : [...s, screen]));
    },
    [fx],
  );
  const back = useCallback(() => {
    fx('back');
    setStack((s) => (s.length > 1 ? s.slice(0, -1) : s));
  }, [fx]);
  const openMenu = useCallback(() => {
    fx('menuOpen');
    setMenu(true);
  }, [fx]);
  const closeMenu = useCallback(() => {
    fx('menuClose');
    setMenu(false);
  }, [fx]);

  // A game that left the library takes its screens with it.
  useEffect(() => {
    if (!lib) return;
    setStack((s) => (s.every((x) => !('key' in x) || games.some((g) => g.key === x.key)) ? s : HOME));
  }, [lib, games]);
  useEffect(
    () =>
      api.overlay.onOpenGame((key) => {
        setMenu(false);
        setStack([...HOME, { id: 'game', key }]);
      }),
    [api],
  );

  // Held against an edge, the bump is heard once.
  const repeating = useRef(false);
  const sound = useCallback((s: Sound) => (s === 'edge' && repeating.current ? undefined : fx(s)), [fx]);
  const handler = useRef<Handler>(() => {});
  const typing = useRef<((key: string) => boolean) | null>(null);
  const searched = useRef('');
  const idle = useIdle(settings?.consoleDim ?? true);
  // A message with something to undo or open: View does it, wherever you are.
  const offer = [...toasts].reverse().find((t) => t.action);
  const onAction = (a: Action, from: Family, repeat: boolean) => {
    if (a === 'view' && offer) {
      fx('select');
      offer.action!.run();
      dismissToast(offer.id);
      return;
    }
    repeating.current = repeat;
    handler.current(a, from);
    repeating.current = false;
  };
  const { family, connected } = useConsoleInput(onAction, {
    combo: settings?.overlayPad,
    typing,
    intercept: () => idle.wake() || intro,
  });

  // Say when the controller drops out, and when it is back.
  const pad = useRef<'never' | 'on' | 'lost'>('never');
  useEffect(() => {
    if (connected) {
      if (pad.current === 'lost') toast({ tone: 'success', title: 'Controller connected' });
      pad.current = 'on';
    } else if (pad.current === 'on') {
      toast({ title: 'Controller disconnected', detail: 'Turn it back on, or use the keyboard.' });
      pad.current = 'lost';
    }
  }, [connected, toast]);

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

  const ctx = useMemo<ConsoleContextValue>(
    () => ({ fx: sound, settings, saveSettings, family, handler, typing, layer, open, back, openMenu, starting: setStartingKey, exit, searched, focused }),
    [sound, settings, saveSettings, family, layer, open, back, openMenu, exit, focused],
  );

  const shownKey = 'key' in top ? top.key : homeKey;
  const shown = games.find((g) => g.key === shownKey) ?? null;
  const starting = games.find((g) => g.key === startingKey) ?? null;
  const plain = top.id !== 'home' && top.id !== 'game';

  return (
    <ConsoleContext.Provider value={ctx}>
      <motion.div
        className="console"
        role="dialog"
        aria-modal="true"
        aria-label="Console mode"
        onPointerMove={(e) => (e.movementX || e.movementY) && idle.wake()}
        // Revealed by the curtain lifting, and hidden by it falling: it needs no fade of its own.
        initial={false}
        exit={{ opacity: 1, transition: { duration: 0.2 } }}
      >
        <div className={`console-bg${plain ? ' is-plain' : ''}`} aria-hidden="true">
          <AnimatePresence initial={false}>
            {shown && !intro && (
              <motion.div
                key={shown.key}
                className="console-bg-image"
                initial={{ opacity: 0 }}
                animate={{ opacity: 1, transition: { duration: 0.4, ease } }}
                exit={{ opacity: 0, transition: { duration: 0.4, ease } }}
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
              initial={{ opacity: 0, scale: 0.94 }}
              animate={{ opacity: 1, scale: 1, transition: { duration: dur.slow, ease } }}
              exit={{ opacity: 0, transition: { duration: dur.slow, ease } }}
            >
              <FlagMark size={120} />
            </motion.div>
          )}
        </AnimatePresence>

        {!intro && (
          <>
            <Home front={top.id === 'home'} onGame={setHomeKey} connected={connected} />
            <AnimatePresence initial={false}>
              {top.id !== 'home' && (
                <motion.div
                  key={'key' in top ? `${top.id}:${top.key}` : top.id}
                  className="console-screen"
                  initial={{ opacity: 0, y: reduced ? 0 : 16 }}
                  animate={{ opacity: 1, y: 0, transition: { duration: dur.slow, ease } }}
                  exit={{ opacity: 0, transition: { duration: dur.fast, ease } }}
                >
                  <TopBar connected={connected} />
                  {top.id === 'game' ? (
                    <GameScreen gameKey={top.key} focusSaves={top.saves} />
                  ) : top.id === 'backups' ? (
                    <BackupsScreen gameKey={top.key} slot={top.slot} />
                  ) : top.id === 'search' ? (
                    <SearchScreen />
                  ) : top.id === 'notices' ? (
                    <AlertsScreen />
                  ) : (
                    <SettingsScreen />
                  )}
                </motion.div>
              )}
            </AnimatePresence>
          </>
        )}

        <AnimatePresence>{menu && <ConsoleMenu key="menu" close={closeMenu} />}</AnimatePresence>
        <AnimatePresence>{starting && <Starting key="starting" game={starting} close={() => setStartingKey(null)} />}</AnimatePresence>
        <Idle on={idle.on} />
      </motion.div>
      {/* Only here, so the button to press is drawn like the controller in use. */}
      {consoleMode && <Toasts hint={<Glyph action="view" family={family} />} />}
    </ConsoleContext.Provider>
  );
}
