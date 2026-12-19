import { useEffect, useState } from 'react';
import { AnimatePresence, motion } from 'motion/react';
import { ArrowRight, Download, Minus, RotateCcw, X } from 'lucide-react';
import { Button } from '../../src/components/Button';
import { ProgressButton, type ProgressPhase } from '../../src/components/ProgressButton';
import { dur, ease } from '../../src/lib/motion';
import logo from '../../src/assets/logo.svg';
import { api, type SetupInfo } from './api';

type View = 'install' | 'done' | 'error';

/** The whole setup window: install (or update), then done or a plain error. */
export function Setup() {
  const [info, setInfo] = useState<SetupInfo | null>(null);
  const [dir, setDir] = useState('');
  const [view, setView] = useState<View>('install');
  const [phase, setPhase] = useState<ProgressPhase>('idle');
  const [error, setError] = useState('');
  const [shortcut, setShortcut] = useState(true);

  useEffect(() => {
    api.info().then((i) => {
      setInfo(i);
      setDir(i.defaultDir);
    });
  }, []);

  const busy = phase === 'running';

  const install = async () => {
    setPhase('running');
    try {
      await api.install(info?.update ? null : dir);
      setPhase('success');
      // Let the check draw, then show the finished screen.
      window.setTimeout(() => setView('done'), 900);
    } catch (e) {
      setPhase('error');
      setError(String(e));
      window.setTimeout(() => setView('error'), 700);
    }
  };

  // An update starts by itself: the person already chose to install it in Checkpoint.
  useEffect(() => {
    if (info?.update) void install();
    // Only once, when the details arrive.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [info]);

  const retry = () => {
    setPhase('idle');
    setView('install');
  };

  const change = async () => {
    const picked = await api.pickFolder(dir);
    if (picked) setDir(picked);
  };

  return (
    <div className="setup">
      <header className="setup-bar" data-tauri-drag-region>
        <div className="setup-brand" data-tauri-drag-region>
          <img src={logo} alt="" width={18} height={18} draggable={false} />
          <span className="wordmark">CHECKPOINT</span>
        </div>
        <div className="titlebar-caption">
          <button className="caption-btn" onClick={api.minimize} aria-label="Minimize" tabIndex={-1}>
            <Minus size={14} strokeWidth={1.6} />
          </button>
          <button
            className="caption-btn caption-close"
            onClick={api.close}
            aria-label="Close"
            tabIndex={-1}
            disabled={busy}
            title={busy ? 'Setup is still installing' : undefined}
          >
            <X size={15} strokeWidth={1.6} />
          </button>
        </div>
      </header>

      <main className="setup-body">
        {info && (
          <AnimatePresence mode="wait" initial={false}>
            <motion.section
              key={view}
              className="setup-view"
              initial={{ opacity: 0, y: 8 }}
              animate={{
                opacity: 1,
                y: 0,
                transition: { duration: dur.slow, ease },
              }}
              exit={{ opacity: 0, y: -6, transition: { duration: dur.fast } }}
            >
              {view === 'install' && (
                <>
                  <div className="setup-copy">
                    <h1>{info.update ? 'Updating Checkpoint' : 'Install Checkpoint'}</h1>
                    <p className="setup-lede">
                      {info.update
                        ? `Installing version ${info.version}. Checkpoint opens again when it's done.`
                        : 'Back up your game saves, keep every version, and restore them on any PC.'}
                    </p>
                    {!info.update && <span className="setup-version">Version {info.version}</span>}
                  </div>
                  <div className="setup-foot">
                    {info.update ? (
                      <span className="setup-status">{phase === 'error' ? 'The update stopped.' : 'Updating…'}</span>
                    ) : busy || phase === 'success' ? (
                      <span className="setup-status">{busy ? 'Installing…' : 'Installed'}</span>
                    ) : (
                      <div className="setup-dir">
                        <span className="setup-dir-label">Install to</span>
                        <span className="setup-dir-path" title={dir}>
                          {dir}
                        </span>
                        <button className="setup-link" onClick={change}>
                          Change…
                        </button>
                      </div>
                    )}
                    <ProgressButton phase={phase} icon={<Download size={16} />} onClick={install} runningLabel="Installing Checkpoint" doneLabel="Installed">
                      Install
                    </ProgressButton>
                  </div>
                </>
              )}

              {view === 'done' && (
                <>
                  <div className="setup-copy">
                    <h1>Checkpoint is installed</h1>
                    <p className="setup-lede">
                      You'll find it in the Start menu
                      {shortcut ? ' and on your desktop' : ''}.
                    </p>
                    <label className="setup-check">
                      <input type="checkbox" className="check" checked={shortcut} onChange={(e) => setShortcut(e.target.checked)} />
                      Create a desktop shortcut
                    </label>
                  </div>
                  <div className="setup-foot setup-foot-end">
                    <Button variant="ghost" onClick={() => api.finish(shortcut, false, dir)}>
                      Close
                    </Button>
                    <Button
                      variant="primary"
                      icon={<ArrowRight size={16} />}
                      onClick={() => api.finish(shortcut, true, dir).catch((e) => setError(String(e)))}
                      autoFocus
                    >
                      Open Checkpoint
                    </Button>
                  </div>
                  {error && <p className="setup-note">{error}</p>}
                </>
              )}

              {view === 'error' && (
                <>
                  <div className="setup-copy">
                    <h1>{info.update ? "The update didn't finish" : "Setup didn't finish"}</h1>
                    <p className="setup-lede">{error}</p>
                  </div>
                  <div className="setup-foot setup-foot-end">
                    <Button variant="ghost" onClick={api.close}>
                      Close
                    </Button>
                    <Button variant="primary" icon={<RotateCcw size={16} />} onClick={info.update ? install : retry}>
                      Try again
                    </Button>
                  </div>
                </>
              )}
            </motion.section>
          </AnimatePresence>
        )}
      </main>
    </div>
  );
}
