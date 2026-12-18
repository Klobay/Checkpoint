import { motion } from 'motion/react';
import { Archive, FileDown, Gamepad2, History, Settings as SettingsIcon } from 'lucide-react';
import { useApp, type Route } from './store';
import { formatBytes, formatRelative, plural } from '../lib/format';
import { ProgressBar } from '../components/ProgressBar';
import { dur, ease } from '../lib/motion';
import logo from '../assets/logo.svg';

const NAV: { route: Route; label: string; icon: typeof Gamepad2; key: string }[] = [
  { route: 'library', label: 'Library', icon: Gamepad2, key: '1' },
  { route: 'vault', label: 'Vault', icon: Archive, key: '2' },
  { route: 'import', label: 'Import', icon: FileDown, key: '3' },
  { route: 'activity', label: 'Activity', icon: History, key: '4' },
];

const OP_LABEL: Record<string, string> = { scan: 'Scanning', backup: 'Backing up', restore: 'Restoring' };

export function Sidebar() {
  const { route, navigate, lib, progress } = useApp();
  const needs = lib?.games.filter((g) => g.status === 'changed' || g.status === 'neverBackedUp' || g.status === 'needsReview').length ?? 0;

  const item = (r: Route, label: string, Icon: typeof Gamepad2, badge?: number) => (
    <button
      key={r}
      className={`nav-item${route === r ? ' is-active' : ''}`}
      onClick={() => navigate(r)}
      aria-current={route === r ? 'page' : undefined}
    >
      {route === r && (
        <motion.span className="nav-indicator" layoutId="nav-indicator" transition={{ duration: dur.slow, ease }} />
      )}
      <Icon size={17} strokeWidth={1.8} />
      <span>{label}</span>
      {!!badge && <span className="nav-badge" aria-label={`${badge} need a backup`}>{badge}</span>}
    </button>
  );

  return (
    <aside className="sidebar">
      <div className="brand" data-tauri-drag-region>
        <img src={logo} alt="" width={22} height={22} draggable={false} />
        <span className="wordmark">CHECKPOINT</span>
      </div>
      <nav className="nav" aria-label="Main">
        {NAV.map((n) => item(n.route, n.label, n.icon, n.route === 'library' ? needs : undefined))}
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
                <span>{lib.vaultError ? 'Vault unavailable' : `Vault ${formatBytes(lib.vaultBytes)}`}</span>
              </div>
              <div className="faint">
                {lib.scannedAt ? `Scanned ${formatRelative(lib.scannedAt)}` : plural(lib.games.length, 'game')}
              </div>
            </div>
          )
        )}
        {item('settings', 'Settings', SettingsIcon)}
      </div>
    </aside>
  );
}
