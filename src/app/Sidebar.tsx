import { motion } from 'motion/react';
import { useApp } from './store';
import { formatBytes, formatRelative, plural } from '../lib/format';
import { launcherCounts } from '../lib/library';
import { ProgressBar } from '../components/ProgressBar';
import { dur, ease } from '../lib/motion';

const OP_LABEL: Record<string, string> = { scan: 'Scanning', backup: 'Backing up', restore: 'Restoring', switch: 'Switching' };

/** Launchers and the games added by hand. Picking one shows its games in the Library. */
export function Sidebar() {
  const { route, lib, progress, launcher, showLauncher } = useApp();
  const entries = launcherCounts(lib?.games ?? []);
  const inLibrary = route === 'library';

  return (
    <aside className="sidebar">
      <div className="sidebar-label">Games</div>
      <nav className="nav" aria-label="Launchers">
        {lib
          ? entries.map((l) => {
              const active = inLibrary && launcher === l.value;
              return (
                <button
                  key={l.value}
                  className={`nav-item${active ? ' is-active' : ''}`}
                  onClick={() => showLauncher(l.value)}
                  aria-current={active ? 'page' : undefined}
                >
                  {active && <motion.span className="nav-indicator" layoutId="nav-indicator" transition={{ duration: dur.slow, ease }} />}
                  <span className="truncate">{l.label}</span>
                  <span className="nav-count">{l.count}</span>
                </button>
              );
            })
          : [0, 1, 2].map((i) => <div key={i} className="nav-skeleton" aria-hidden="true" />)}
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
      </div>
    </aside>
  );
}
