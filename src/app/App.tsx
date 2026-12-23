import { useCallback, useEffect, useState } from 'react';
import { AnimatePresence, MotionConfig, motion, useReducedMotion } from 'motion/react';
import { useApp, type Route } from './store';
import { TitleBar } from './TitleBar';
import { Sidebar } from './Sidebar';
import { Toasts } from './Toasts';
import { SPLASH_ZOOM, Splash } from './Splash';
import { Library } from '../screens/Library/Library';
import { Backup } from '../screens/Backup/Backup';
import { Import } from '../screens/Import/Import';
import { Activity } from '../screens/Activity/Activity';
import { GamePage } from '../screens/Game/GamePage';
import { SettingsScreen } from '../screens/Settings/Settings';
import { Stats } from '../screens/Stats/Stats';
import { RestoreWizard } from '../features/restore/RestoreWizard';
import { AddGameDialog } from '../features/addGame/AddGameDialog';
import { ConfirmDialog } from '../features/confirm/ConfirmDialog';
import { ConsoleMode } from '../features/console/ConsoleMode';
import { WhatsNew } from '../features/whatsNew/WhatsNew';
import { screenVariants } from '../lib/motion';
import { setOverlayOpen } from '../lib/overlayState';
import { getExpandOrigin, screenTransition } from '../lib/expand';

const SCREENS: Record<Route, () => React.JSX.Element | null> = {
  library: Library,
  game: GamePage,
  backup: Backup,
  import: Import,
  activity: Activity,
  stats: Stats,
  settings: SettingsScreen,
};
/** Ctrl+1 and Ctrl+2. */
const KEYS: Route[] = ['library', 'settings'];

type Intro = 'splash' | 'reveal' | 'done';
const prefersReduced = () => window.matchMedia('(prefers-reduced-motion: reduce)').matches;

export function App() {
  // The opening plays once per launch; with reduced motion the app is simply there.
  const [intro, setIntro] = useState<Intro>(() => (prefersReduced() ? 'done' : 'splash'));
  const reveal = useCallback(() => setIntro('reveal'), []);
  const finish = useCallback(() => setIntro('done'), []);
  const { api, route, prevRoute, navigate, selectedKey, openGame, consoleMode, setConsoleMode } = useApp();
  const reduced = useReducedMotion() ?? false;
  const t = screenTransition(route, prevRoute, selectedKey, getExpandOrigin(), reduced);
  // Growing or shrinking a game's page: both screens stay up, the page on top.
  const layered = t.kind === 'expand' || t.kind === 'collapse';
  const Screen = SCREENS[route];

  useEffect(() => api.overlay.onOpenGame((key) => !consoleMode && openGame(key)), [api, consoleMode, openGame]);
  useEffect(() => {
    const offShown = api.overlay.onShown(() => setOverlayOpen(true));
    const offHidden = api.overlay.onHidden(() => setOverlayOpen(false));
    return () => {
      offShown();
      offHidden();
    };
  }, [api]);

  // Ctrl+1 and Ctrl+2 jump between the Library and Settings; F11 opens or leaves console mode.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'F11' && !e.ctrlKey && !e.altKey && !e.shiftKey) {
        e.preventDefault();
        setConsoleMode(!consoleMode);
        return;
      }
      if (!e.ctrlKey || e.altKey || e.shiftKey) return;
      const i = Number(e.key) - 1;
      if (i >= 0 && i < KEYS.length) {
        e.preventDefault();
        navigate(KEYS[i]);
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [navigate, consoleMode, setConsoleMode]);

  return (
    <MotionConfig reducedMotion="user">
      <motion.div
        className="shell"
        // Behind console mode: out of reach of the keyboard and screen readers.
        inert={consoleMode}
        initial={false}
        animate={
          intro === 'splash'
            ? { opacity: 0, scale: 1.06 }
            : {
                opacity: 1,
                scale: 1,
                // Comes through as the flag that filled the window dissolves.
                transition: { delay: SPLASH_ZOOM.duration * SPLASH_ZOOM.filled * 0.8, duration: 0.5, ease: [0.2, 0.8, 0.2, 1] },
              }
        }
      >
        <Sidebar />
        <div className="main">
          <TitleBar />
          <AnimatePresence mode={layered ? 'popLayout' : 'wait'} initial={false} custom={t}>
            <motion.main
              key={route === 'game' ? `game-${selectedKey}` : route}
              className="screen"
              onScroll={(e) => e.currentTarget.toggleAttribute('data-scrolled', e.currentTarget.scrollTop > 4)}
              style={{ zIndex: route === 'game' ? 2 : 1 }}
              custom={t}
              variants={screenVariants}
              initial="enter"
              animate="center"
              exit="exit"
            >
              <Screen />
            </motion.main>
          </AnimatePresence>
        </div>
      </motion.div>
      <ConsoleMode />
      <RestoreWizard />
      <AddGameDialog />
      <ConfirmDialog />
      <WhatsNew ready={intro === 'done'} />
      {/* Console mode shows them itself, with the button to press. */}
      {!consoleMode && <Toasts />}
      {intro !== 'done' && <Splash onReveal={reveal} onDone={finish} />}
    </MotionConfig>
  );
}
