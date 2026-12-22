import { useEffect, useState } from 'react';
import { AnimatePresence, motion, MotionConfig } from 'motion/react';
import { FolderOpen, RotateCcw, Trash2 } from 'lucide-react';
import { Button } from '../../src/components/Button';
import { ProgressButton, type ProgressPhase } from '../../src/components/ProgressButton';
import { errorText } from '../../src/lib/errors';
import { dur, ease } from '../../src/lib/motion';
import { uninstallApi as api } from './api';
import { SetupBar } from './SetupBar';
import './setup.css';

type View = 'ask' | 'done' | 'error';

/** The uninstall window: ask, remove, then say where the backups are. */
export function Uninstall() {
  const [backups, setBackups] = useState<string[] | null>(null);
  const [view, setView] = useState<View>('ask');
  const [phase, setPhase] = useState<ProgressPhase>('idle');
  const [error, setError] = useState('');
  const [settings, setSettings] = useState(false);

  useEffect(() => {
    api.info().then(
      (i) => setBackups(i.backups),
      () => setBackups([]),
    );
  }, []);

  const busy = phase === 'running';

  const remove = async () => {
    setPhase('running');
    setView('ask');
    try {
      await api.uninstall(settings);
      setPhase('success');
      window.setTimeout(() => setView('done'), 900);
    } catch (e) {
      setPhase('error');
      setError(errorText(e));
      window.setTimeout(() => setView('error'), 700);
    }
  };

  const folders = backups && backups.length > 0 && (
    <ul className="setup-folders" aria-label="Folders with your backups">
      {backups.map((dir) => (
        <li key={dir} title={dir}>
          {dir}
        </li>
      ))}
    </ul>
  );

  return (
    <MotionConfig reducedMotion="user">
      <div className="setup">
        <SetupBar busy={busy} busyTitle="Checkpoint is still being removed" minimize={api.minimize} close={api.close} />
        <main className="setup-body">
          {backups && (
            <AnimatePresence mode="wait" initial={false}>
              <motion.section
                key={view}
                className="setup-view"
                initial={{ opacity: 0, y: 8 }}
                animate={{ opacity: 1, y: 0, transition: { duration: dur.slow, ease } }}
                exit={{ opacity: 0, y: -6, transition: { duration: dur.fast } }}
              >
                {view === 'ask' && (
                  <>
                    <div className="setup-copy">
                      <h1>Uninstall Checkpoint</h1>
                      <p className="setup-lede">
                        {folders ? 'Your backups stay where they are, and so do your saves.' : 'Your games and their saves stay as they are.'}
                      </p>
                      {folders}
                      <label className="setup-check">
                        <input
                          type="checkbox"
                          className="check"
                          checked={settings}
                          disabled={phase !== 'idle'}
                          onChange={(e) => setSettings(e.target.checked)}
                        />
                        Also remove settings, playtime and favorites
                      </label>
                    </div>
                    <div className="setup-foot">
                      <span className="setup-status" role="status">
                        {busy ? 'Closing and removing Checkpoint…' : phase === 'success' ? 'Removed' : ''}
                      </span>
                      <div className="setup-actions">
                        {phase === 'idle' && (
                          <Button variant="ghost" onClick={api.close}>
                            Cancel
                          </Button>
                        )}
                        <ProgressButton phase={phase} icon={<Trash2 size={16} />} onClick={remove} runningLabel="Removing Checkpoint" doneLabel="Removed">
                          Uninstall
                        </ProgressButton>
                      </div>
                    </div>
                  </>
                )}

                {view === 'done' && (
                  <>
                    <div className="setup-copy">
                      <h1>Checkpoint is removed</h1>
                      <p className="setup-lede">
                        {folders ? 'Your backups are still here. Install Checkpoint again to use them.' : 'Your games and their saves are as they were.'}
                      </p>
                      {folders}
                    </div>
                    <div className="setup-foot setup-foot-end">
                      {folders && (
                        <Button variant="ghost" icon={<FolderOpen size={16} />} onClick={() => api.openBackups()}>
                          Open backups folder
                        </Button>
                      )}
                      <Button variant="primary" onClick={api.close} autoFocus>
                        Close
                      </Button>
                    </div>
                  </>
                )}

                {view === 'error' && (
                  <>
                    <div className="setup-copy">
                      <h1>Uninstalling didn't finish</h1>
                      <p className="setup-lede">{error}</p>
                    </div>
                    <div className="setup-foot setup-foot-end">
                      <Button variant="ghost" onClick={api.close}>
                        Close
                      </Button>
                      <Button variant="primary" icon={<RotateCcw size={16} />} onClick={remove}>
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
    </MotionConfig>
  );
}
