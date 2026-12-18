import { motion } from 'motion/react';
import { Minus, Settings as SettingsIcon, Square, X } from 'lucide-react';
import { useApp, type Route } from './store';
import { Bell } from '../features/notifications/Bell';
import { dur, ease } from '../lib/motion';
import logo from '../assets/logo.svg';

export const TABS: { route: Route; label: string }[] = [
  { route: 'library', label: 'Library' },
  { route: 'vault', label: 'Vault' },
  { route: 'import', label: 'Import' },
  { route: 'activity', label: 'Activity' },
];

/** Frameless window chrome: wordmark and sections on the left; bell, settings and window buttons on the right. */
export function TopBar() {
  const { api, route, navigate } = useApp();
  // A game's page belongs to the Library.
  const current = route === 'game' ? 'library' : route;
  return (
    <header className="topbar" data-tauri-drag-region onDoubleClick={(e) => e.target === e.currentTarget && api.window.toggleMaximize()}>
      <div className="brand" data-tauri-drag-region>
        <img src={logo} alt="" width={20} height={20} draggable={false} />
        <span className="wordmark">CHECKPOINT</span>
      </div>
      <nav className="tabs" aria-label="Sections">
        {TABS.map((t) => (
          <button
            key={t.route}
            className={`tab${current === t.route ? ' is-active' : ''}`}
            aria-current={current === t.route ? 'page' : undefined}
            onClick={() => navigate(t.route)}
          >
            {t.label}
            {current === t.route && <motion.span className="tab-indicator" layoutId="tab-indicator" transition={{ duration: dur.slow, ease }} />}
          </button>
        ))}
      </nav>
      <div className="topbar-spacer" data-tauri-drag-region />
      <div className="topbar-tools">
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
