import { useEffect } from 'react';
import { AnimatePresence, MotionConfig, motion, useReducedMotion } from 'motion/react';
import { useApp, type Route } from './store';
import { TitleBar } from './TitleBar';
import { Sidebar } from './Sidebar';
import { Toasts } from './Toasts';
import { Library } from '../screens/Library/Library';
import { Vault } from '../screens/Vault/Vault';
import { Backup } from '../screens/Backup/Backup';
import { Import } from '../screens/Import/Import';
import { Activity } from '../screens/Activity/Activity';
import { GamePage } from '../screens/Game/GamePage';
import { SettingsScreen } from '../screens/Settings/Settings';
import { RestoreWizard } from '../features/restore/RestoreWizard';
import { AddGameDialog } from '../features/addGame/AddGameDialog';
import { ConfirmDialog } from '../features/confirm/ConfirmDialog';
import { screenVariants } from '../lib/motion';
import { getExpandOrigin, screenTransition } from '../lib/expand';

const SCREENS: Record<Route, () => React.JSX.Element | null> = {
  library: Library,
  game: GamePage,
  vault: Vault,
  backup: Backup,
  import: Import,
  activity: Activity,
  settings: SettingsScreen,
};
const ORDER: Route[] = ['library', 'vault', 'backup', 'import', 'activity', 'settings'];


export function App() {
  const { route, prevRoute, navigate, selectedKey } = useApp();
  const reduced = useReducedMotion() ?? false;
  const t = screenTransition(route, prevRoute, selectedKey, getExpandOrigin(), reduced);
  // Growing or shrinking a game's page: both screens stay up, the page on top.
  const layered = t.kind === 'expand' || t.kind === 'collapse';
  const Screen = SCREENS[route];

  // Ctrl+1..6 jumps between sections.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!e.ctrlKey || e.altKey || e.shiftKey) return;
      const i = Number(e.key) - 1;
      if (i >= 0 && i < ORDER.length) {
        e.preventDefault();
        navigate(ORDER[i]);
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [navigate]);

  return (
    <MotionConfig reducedMotion="user">
      <div className="shell">
        <div className="ambient" aria-hidden="true" />
        <Sidebar />
        <div className="main">
          <TitleBar />
          <AnimatePresence mode={layered ? 'popLayout' : 'wait'} initial={false} custom={t}>
            <motion.main
              key={route === 'game' ? `game-${selectedKey}` : route}
              className="screen"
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
      </div>
      <RestoreWizard />
      <AddGameDialog />
      <ConfirmDialog />
      <Toasts />
    </MotionConfig>
  );
}
