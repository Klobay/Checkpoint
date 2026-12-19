import type { ReactNode } from 'react';
import { motion } from 'motion/react';
import { DatabaseBackup, FileDown, Gamepad2, History, ScrollText, Settings as SettingsIcon } from 'lucide-react';
import { CountUp } from '../components/CountUp';
import { useApp, type Route } from './store';
import { formatBytes, formatRelative, plural } from '../lib/format';
import { ProgressBar } from '../components/ProgressBar';
import { dur, ease } from '../lib/motion';
import logo from '../assets/logo-mark.svg';
import { UpdateDot } from '../components/UpdateDot';

const NAV: { route: Route; label: string; icon: typeof Gamepad2 }[] = [
  { route: 'library', label: 'Library', icon: Gamepad2 },
  { route: 'vault', label: 'History', icon: History },
  { route: 'backup', label: 'Backup', icon: DatabaseBackup },
  { route: 'import', label: 'Import', icon: FileDown },
  { route: 'activity', label: 'Activity', icon: ScrollText },
];

const OP_LABEL: Record<string, string> = { scan: 'Scanning', backup: 'Backing up', restore: 'Restoring', switch: 'Switching' };

export function Sidebar() {
  const { route, navigate, lib, progress, update } = useApp();
  // A game's page belongs to the Library.
  const current = route === 'game' ? 'library' : route;

  const item = (r: Route, label: string, Icon: typeof Gamepad2, extra?: ReactNode) => (
    <button key={r} className={`nav-item${current === r ? ' is-active' : ''}`} onClick={() => navigate(r)} aria-current={current === r ? 'page' : undefined}>
      {current === r && <motion.span className="nav-indicator" layoutId="nav-indicator" transition={{ duration: dur.slow, ease }} />}
      <Icon size={17} strokeWidth={1.8} />
      <span>{label}</span>
      {extra}
    </button>
  );

  return (
    <aside className="sidebar">
      <div className="brand" data-tauri-drag-region>
        <img src={logo} alt="" width={24} height={24} draggable={false} />
        <span className="wordmark">CHECKPOINT</span>
      </div>
      <nav className="nav" aria-label="Main">
        {NAV.map((n) => item(n.route, n.label, n.icon))}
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
                <span>{lib.vaultError ? 'History unavailable' : <>History <CountUp value={lib.vaultBytes} format={formatBytes} /></>}</span>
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
