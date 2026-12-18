import { motion } from 'motion/react';
import { Archive, FileDown, Gamepad2, History, Minus, Settings as SettingsIcon, Square, X } from 'lucide-react';
import { useApp, type Route } from './store';
import { Bell } from '../features/notifications/Bell';
import { dur, ease } from '../lib/motion';
import logo from '../assets/logo.svg';

export const TABS: { route: Route; label: string; icon: typeof Gamepad2 }[] = [
  { route: 'library', label: 'Library', icon: Gamepad2 },
  { route: 'vault', label: 'Vault', icon: Archive },
  { route: 'import', label: 'Import', icon: FileDown },
  { route: 'activity', label: 'Activity', icon: History },
];

/** The window's own strip: app name, drag area and the window buttons. Nothing else. */
export function TitleStrip() {
  const { api } = useApp();
  return (
    <header className="titlestrip" data-tauri-drag-region onDoubleClick={(e) => e.target === e.currentTarget && api.window.toggleMaximize()}>
      <div className="brand" data-tauri-drag-region>
        <img src={logo} alt="" width={16} height={16} draggable={false} />
        <span className="wordmark">CHECKPOINT</span>
      </div>
      <div className="titlestrip-spacer" data-tauri-drag-region />
      <div className="titlebar-caption">
        <button className="caption-btn" onClick={() => api.window.minimize()} aria-label="Minimize" tabIndex={-1}>
          <Minus size={14} strokeWidth={1.6} />
        </button>
        <button className="caption-btn" onClick={() => api.window.toggleMaximize()} aria-label="Maximize" tabIndex={-1}>
          <Square size={11} strokeWidth={1.6} />
        </button>
        <button className="caption-btn caption-close" onClick={() => api.window.close()} aria-label="Close" tabIndex={-1}>
          <X size={15} strokeWidth={1.6} />
        </button>
      </div>
    </header>
  );
}

/** Above the page: the sections pill on the left; notifications and settings on the right. */
export function NavBar() {
  const { route, navigate } = useApp();
  // A game's page belongs to the Library.
  const current = route === 'game' ? 'library' : route;
  return (
    <div className="navbar">
      <nav className="tabs" aria-label="Sections">
        {TABS.map((t) => (
          <button
            key={t.route}
            className={`tab${current === t.route ? ' is-active' : ''}`}
            aria-current={current === t.route ? 'page' : undefined}
            onClick={() => navigate(t.route)}
          >
            {current === t.route && <motion.span className="tab-pill" layoutId="tab-pill" transition={{ duration: dur.slow, ease }} />}
            <t.icon size={16} strokeWidth={1.9} />
            <span>{t.label}</span>
          </button>
        ))}
      </nav>
      <div className="navbar-tools">
        <Bell />
        <button
          className={`icon-btn${route === 'settings' ? ' is-active' : ''}`}
          onClick={() => navigate('settings')}
          aria-label="Settings"
          aria-current={route === 'settings' ? 'page' : undefined}
          title="Settings"
        >
          <SettingsIcon size={17} strokeWidth={1.8} />
        </button>
      </div>
    </div>
  );
}
