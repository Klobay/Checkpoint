import type { ReactNode } from 'react';
import { motion } from 'motion/react';
import { BarChart3, Gamepad2, Settings as SettingsIcon, Star } from 'lucide-react';
import { CountUp } from '../components/CountUp';
import { useApp, useProgress } from './store';
import { formatBytes, formatRelative, plural } from '../lib/format';
import { ProgressBar } from '../components/ProgressBar';
import { dur, ease } from '../lib/motion';
import { FlagMark } from '../components/FlagMark';
import { UpdateDot } from '../components/UpdateDot';

type Place = 'library' | 'favorites' | 'stats' | 'settings';

const OP_LABEL: Record<string, string> = { scan: 'Scanning', backup: 'Backing up', restore: 'Restoring', switch: 'Switching' };

export function Sidebar() {
  const { route, navigate, launcher, showLauncher, lib, update } = useApp();
  const progress = useProgress();
  const inLibrary = route === 'library' || route === 'game';
  const current: Place = inLibrary ? (launcher === 'favorites' ? 'favorites' : 'library') : route === 'stats' ? 'stats' : 'settings';
  const go: Record<Place, () => void> = {
    library: () => showLauncher(launcher === 'favorites' ? 'all' : launcher),
    favorites: () => showLauncher('favorites'),
    stats: () => navigate('stats'),
    settings: () => navigate('settings'),
  };
  const favorites = lib?.games.filter((g) => g.favorite).length ?? 0;

  const item = (r: Place, label: string, Icon: typeof Gamepad2, extra?: ReactNode) => (
    <button key={r} className={`nav-item${current === r ? ' is-active' : ''}`} onClick={go[r]} aria-current={current === r ? 'page' : undefined}>
      {current === r && <motion.span className="nav-indicator" layoutId="nav-indicator" transition={{ duration: dur.slow, ease }} />}
      <Icon size={17} strokeWidth={1.8} />
      <span>{label}</span>
      {extra}
    </button>
  );

  return (
    <aside className="sidebar">
      <div className="brand" data-tauri-drag-region>
        <FlagMark size={23} />
        <span className="wordmark">CHECKPOINT</span>
      </div>
      <nav className="nav" aria-label="Main">
        {item('library', 'Library', Gamepad2)}
        {item('favorites', 'Favorites', Star, favorites > 0 ? <span className="nav-count">{favorites}</span> : undefined)}
        {item('stats', 'Stats', BarChart3)}
      </nav>
      <div className="sidebar-spacer" />
      <div className="sidebar-foot">
        {progress && progress.done < progress.total ? (
          <div className="op-status" role="status">
            <div className="op-line">
              <span>{OP_LABEL[progress.op] ?? 'Working'}</span>
              <span className="faint truncate">{progress.label}</span>
            </div>
            <ProgressBar value={progress.op === 'scan' ? null : progress.done / progress.total} label={OP_LABEL[progress.op]} />
          </div>
        ) : (
          lib && (
            <div className="vault-status">
              <div className="vault-line">
                <span className={`dot ${lib.vaultError ? 'dot-danger' : 'dot-success'}`} />
                <span>
                  {lib.vaultError ? (
                    'Backups unavailable'
                  ) : (
                    <>
                      Backups <CountUp value={lib.vaultBytes} format={formatBytes} />
                    </>
                  )}
                </span>
              </div>
              <div className="faint">{lib.scannedAt ? `Scanned ${formatRelative(lib.scannedAt)}` : plural(lib.games.length, 'game')}</div>
            </div>
          )
        )}
        {item(
          'settings',
          'Settings',
          SettingsIcon,
          update && (
            <span className="update-badge" title={`Version ${update.version} is ready to install`}>
              <UpdateDot />v{update.version}
            </span>
          ),
        )}
      </div>
    </aside>
  );
}
