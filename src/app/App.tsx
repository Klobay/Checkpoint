import { useEffect } from 'react';
import { AnimatePresence, MotionConfig, motion } from 'motion/react';
import { useApp, type Route } from './store';
import { NavBar, TitleStrip } from './TopBar';
import { Sidebar } from './Sidebar';
import { Toasts } from './Toasts';
import { Library } from '../screens/Library/Library';
import { Vault } from '../screens/Vault/Vault';
import { Import } from '../screens/Import/Import';
import { Activity } from '../screens/Activity/Activity';
import { GamePage } from '../screens/Game/GamePage';
import { SettingsScreen } from '../screens/Settings/Settings';
import { RestoreWizard } from '../features/restore/RestoreWizard';
import { AddGameDialog } from '../features/addGame/AddGameDialog';
import { ConfirmDialog } from '../features/confirm/ConfirmDialog';
import { fadeSlide } from '../lib/motion';

const SCREENS: Record<Route, () => React.JSX.Element | null> = {
  library: Library,
  game: GamePage,
  vault: Vault,
  import: Import,
  activity: Activity,
  settings: SettingsScreen,
};
const ORDER: Route[] = ['library', 'vault', 'import', 'activity', 'settings'];

export function App() {
  const { route, navigate, selectedKey } = useApp();
  const Screen = SCREENS[route];

  // Ctrl+1..5 jumps between sections.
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
        <TitleStrip />
        <div className="body">
          <Sidebar />
          <div className="main">
            <NavBar />
            <AnimatePresence mode="wait" initial={false}>
              <motion.main key={route === 'game' ? `game-${selectedKey}` : route} className="screen" {...fadeSlide(6)}>
                <Screen />
              </motion.main>
            </AnimatePresence>
          </div>
        </div>
      </div>
      <RestoreWizard />
      <AddGameDialog />
      <ConfirmDialog />
      <Toasts />
    </MotionConfig>
  );
}
