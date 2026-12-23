import { useCallback, useEffect, useRef, useState } from 'react';
import { AnimatePresence, motion } from 'motion/react';
import { AlertTriangle, ArrowRight, Check, CheckCircle2, FolderInput, HardDrive, Info, Monitor, XCircle } from 'lucide-react';
import { useApp, useProgress } from '../../app/store';
import { otherSaveWarning } from '../../lib/saves';
import type { ImportPreview, RestoreOutcome, RestorePlan } from '../../api';
import { Dialog } from '../../components/Dialog';
import { Button } from '../../components/Button';
import { ProgressButton, useDoneFlash } from '../../components/ProgressButton';
import { Switch } from '../../components/Switch';
import { ProgressBar } from '../../components/ProgressBar';
import { Cover } from '../../components/Cover';
import { formatBytes, formatDateTime, formatRelative, plural } from '../../lib/format';
import { dur, ease } from '../../lib/motion';
import { planCounts } from '../../lib/restorePlan';
import { PlanTable } from './PlanTable';
import { errorText } from '../../lib/errors';

type Step = 'identify' | 'review' | 'running' | 'done';

const STEPS: { id: Step; label: string }[] = [
  { id: 'identify', label: 'Identify' },
  { id: 'review', label: 'Check changes' },
  { id: 'done', label: 'Restore' },
];

const MATCH_TEXT: Record<string, string> = {
  key: 'Matched to this game in your library',
  steam: 'Matched by its Steam app ID',
  gog: 'Matched by its GOG ID',
  title: 'Matched by name',
};

function Stepper({ step }: { step: Step }) {
  const current = step === 'running' ? 'done' : step;
  const at = STEPS.findIndex((s) => s.id === current);
  return (
    <ol className="stepper" aria-label="Restore steps">
      {STEPS.map((s, i) => {
        const state = i < at || (step === 'done' && i === at) ? 'done' : i === at ? 'current' : 'todo';
        return (
          <li key={s.id} className={`step is-${state}`} aria-current={state === 'current' ? 'step' : undefined}>
            <span className="step-num">{state === 'done' ? <Check size={12} strokeWidth={3} /> : i + 1}</span>
            <span>{s.label}</span>
            {i < STEPS.length - 1 && <span className="step-line" />}
          </li>
        );
      })}
    </ol>
  );
}

function SuccessMark() {
  return (
    <svg width="56" height="56" viewBox="0 0 56 56" className="success-mark" aria-hidden="true">
      <motion.circle
        cx="28"
        cy="28"
        r="26"
        fill="none"
        stroke="var(--success)"
        strokeWidth="2.5"
        initial={{ pathLength: 0, opacity: 0 }}
        animate={{ pathLength: 1, opacity: 1, transition: { duration: dur.slow * 1.6, ease } }}
      />
      <motion.path
        d="M17 29l7.5 7.5L39 21"
        fill="none"
        stroke="var(--success)"
        strokeWidth="3"
        strokeLinecap="round"
        strokeLinejoin="round"
        initial={{ pathLength: 0 }}
        animate={{ pathLength: 1, transition: { duration: dur.slow, ease, delay: dur.slow } }}
      />
    </svg>
  );
}

export function RestoreWizard() {
  const { restore, openRestore, api, toast, refresh, openGame } = useApp();
  const progress = useProgress();
  const [step, setStep] = useState<Step>('identify');
  const [flash, showFlash] = useDoneFlash(750);
  const [preview, setPreview] = useState<ImportPreview | null>(null);
  const [plan, setPlan] = useState<RestorePlan | null>(null);
  const [overrides, setOverrides] = useState<Record<number, string>>({});
  const [keepCopy, setKeepCopy] = useState(true);
  const [safety, setSafety] = useState(true);
  const [outcome, setOutcome] = useState<RestoreOutcome | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [undoing, setUndoing] = useState(false);

  const open = !!restore;
  const importing = restore?.mode === 'import';
  const gameKey = preview?.matchedKey ?? restore?.gameKey ?? null;

  // Answers for a restore that was closed meanwhile are dropped.
  const asked = useRef(0);
  const loadPlan = useCallback(
    async (archive: string, key: string | null, ov: Record<number, string>) => {
      const mine = ++asked.current;
      setLoading(true);
      setError(null);
      try {
        const p = await api.planRestore(archive, key, ov);
        if (mine === asked.current) setPlan(p);
      } catch (e) {
        if (mine === asked.current) setError(errorText(e));
      } finally {
        if (mine === asked.current) setLoading(false);
      }
    },
    [api],
  );

  // Reset and start whenever a new restore is requested.
  useEffect(() => {
    if (!restore) return;
    setPreview(null);
    setPlan(null);
    setOverrides({});
    setOutcome(null);
    setError(null);
    setSafety(true);
    setKeepCopy(true);
    if (restore.mode === 'vault') {
      setStep('review');
      loadPlan(restore.archive, restore.gameKey ?? null, {});
      return;
    }
    const mine = ++asked.current;
    const now = () => mine === asked.current;
    setStep('identify');
    setLoading(true);
    api
      .inspectArchive(restore.archive)
      .then((p) => now() && setPreview(p))
      .catch((e) => now() && setError(errorText(e)))
      .finally(() => now() && setLoading(false));
  }, [restore, api, loadPlan]);

  const close = () => {
    if (step === 'running') return;
    openRestore(null);
  };

  const fromIdentify = async () => {
    if (!restore || !preview) return;
    if (keepCopy && !preview.inVault) {
      try {
        await api.importArchive(restore.archive);
      } catch (e) {
        toast({ tone: 'danger', title: 'Could not keep a copy of the file', detail: errorText(e) });
      }
    }
    setStep('review');
    loadPlan(restore.archive, preview.matchedKey, {});
  };

  const chooseFolder = async (i: number) => {
    if (!restore || !plan) return;
    const dir = await api.pickFolder(`Where should ${plan.game.title} saves go?`);
    if (!dir) return;
    const ov = { ...overrides, [i]: dir };
    setOverrides(ov);
    await loadPlan(restore.archive, gameKey, ov);
  };

  const counts = plan && planCounts(plan);
  const missing = !!plan?.roots.some((r) => !r.target);
  /** Files are replaced or removed, so they are backed up first. */
  const mustKeep = !!counts && counts.replace + counts.remove > 0;

  const run = async () => {
    if (!plan) return;
    setStep('running');
    setError(null);
    try {
      const out = await api.applyRestore(plan, safety || mustKeep);
      setOutcome(out);
      // Let the button draw its check before the summary replaces the step.
      showFlash(out.failed ? 'error' : 'success');
      await new Promise((r) => setTimeout(r, 750));
      setStep('done');
      refresh();
    } catch (e) {
      showFlash('error');
      await new Promise((r) => setTimeout(r, 750));
      setError(errorText(e));
      setStep('review');
    }
  };

  const undo = async () => {
    if (!outcome) return;
    setUndoing(true);
    try {
      await api.undoRestore(outcome);
      toast({ tone: 'success', title: 'Restore undone', detail: 'Your previous saves are back.' });
      openRestore(null);
      refresh();
    } catch (e) {
      toast({ tone: 'danger', title: 'Could not undo the restore', detail: errorText(e) });
    } finally {
      setUndoing(false);
    }
  };

  const finish = () => {
    if (importing && preview?.matchedKey) openGame(preview.matchedKey);
    openRestore(null);
  };

  const title = plan?.game.title ?? preview?.title ?? 'Restore saves';
  const restorePct = progress?.op === 'restore' ? progress.done / Math.max(1, progress.total) : null;

  // ---------- Footer per step ----------
  let footer: React.ReactNode = null;
  if (step === 'identify') {
    footer = (
      <>
        <Button variant="ghost" onClick={close}>
          Cancel
        </Button>
        <Button variant="primary" onClick={fromIdentify} disabled={!preview} loading={loading && !!preview} icon={<ArrowRight size={16} />}>
          Continue
        </Button>
      </>
    );
  } else if (step === 'review' || step === 'running') {
    footer = (
      <>
        <Button variant="ghost" onClick={importing ? () => setStep('identify') : close} disabled={step === 'running'}>
          {importing ? 'Back' : 'Cancel'}
        </Button>
        <ProgressButton
          phase={flash ?? (step === 'running' ? 'running' : 'idle')}
          progress={restorePct}
          onClick={run}
          disabled={!counts || counts.nothing || missing || loading}
          runningLabel={`Restoring ${plan?.game.title ?? 'saves'}`}
          doneLabel={outcome?.failed ? 'Restore stopped' : 'Restore finished'}
        >
          Restore this backup
        </ProgressButton>
      </>
    );
  } else if (step === 'done') {
    footer = outcome?.putBack ? (
      <Button variant="primary" onClick={close} data-autofocus>
        Close
      </Button>
    ) : outcome?.failed ? (
      <>
        <Button onClick={close}>Keep as is</Button>
        <Button variant="primary" onClick={undo} loading={undoing} disabled={!outcome.safetyBackup && outcome.created.length === 0}>
          Undo changes
        </Button>
      </>
    ) : (
      <>
        <Button variant="ghost" onClick={undo} loading={undoing} disabled={!outcome?.safetyBackup && !outcome?.created.length}>
          Undo restore
        </Button>
        <Button variant="primary" onClick={finish} data-autofocus>
          Done
        </Button>
      </>
    );
  }

  return (
    <Dialog open={open} onClose={close} title={title} marker="Restore" width={780} footer={footer} locked={step === 'running'}>
      {importing && <Stepper step={step} />}

      {error && (
        <div className="callout callout-danger wizard-error" role="alert">
          <XCircle size={16} />
          <span>{error}</span>
        </div>
      )}

      <AnimatePresence mode="wait" initial={false}>
        <motion.div
          key={step}
          initial={{ opacity: 0, x: 8 }}
          animate={{ opacity: 1, x: 0, transition: { duration: dur.slow, ease } }}
          exit={{ opacity: 0, x: -8, transition: { duration: dur.fast, ease } }}
        >
          {step === 'identify' &&
            (loading && !preview ? (
              <div className="wizard-loading">
                <ProgressBar value={null} label="Reading the backup file" />
                <span className="faint">Reading the backup file and checking every file…</span>
              </div>
            ) : (
              preview && (
                <div className="identify">
                  <Cover
                    game={{ key: preview.matchedKey ?? preview.archiveKey, title: preview.title, hasArt: false, steamId: preview.steamId }}
                    className="identify-cover"
                  />
                  <div className="identify-body">
                    <h3>{preview.title}</h3>
                    <div className="faint">
                      Backed up on {preview.machine} · {formatDateTime(preview.created)}
                    </div>
                    {preview.label && <div className="identify-label">“{preview.label}”</div>}
                    <div className="identify-facts">
                      <span>{plural(preview.fileCount, 'file')}</span>
                      <span>{formatBytes(preview.size)}</span>
                      <span>All files verified</span>
                    </div>
                    <ul className="checks">
                      <li className={preview.matchedKey ? 'ok' : 'warn'}>
                        {preview.matchedKey ? <CheckCircle2 size={16} /> : <AlertTriangle size={16} />}
                        <span>
                          {preview.matchedKey
                            ? MATCH_TEXT[preview.matchedBy ?? 'key']
                            : 'Not in your library. The saves can still be restored to the folders they came from.'}
                        </span>
                      </li>
                      <li className={preview.installed ? 'ok' : 'info'}>
                        {preview.installed ? <HardDrive size={16} /> : <Info size={16} />}
                        <span>
                          {preview.installed ? (
                            <>
                              Installed at <span className="path">{preview.installDir}</span>
                            </>
                          ) : (
                            'Not installed on this PC. You can restore now and the game will find the saves once installed.'
                          )}
                        </span>
                      </li>
                      {preview.hasRegistry && (
                        <li className="info">
                          <Info size={16} />
                          <span>Includes registry settings, which are restored too.</span>
                        </li>
                      )}
                    </ul>
                    {!preview.inVault && (
                      <Switch
                        id="keep-copy"
                        checked={keepCopy}
                        onChange={setKeepCopy}
                        label="Keep a copy in the game's backups"
                        hint="So you can restore it again later without the file."
                      />
                    )}
                  </div>
                </div>
              )
            ))}

          {step === 'review' &&
            (!plan || !counts ? (
              !error && (
                <div className="wizard-loading">
                  <ProgressBar value={null} label="Comparing files" />
                  <span className="faint">Comparing the backup with the files on this PC…</span>
                </div>
              )
            ) : (
              <div className="review">
                <p className="muted">
                  {plan.label ? `“${plan.label}” · ` : ''}Backup from {formatRelative(plan.created)} on {plan.sourceMachine}.
                </p>
                <div className="destination">
                  {plan.roots.map((r, i) => (
                    <div key={i} className={`dest-row${r.target ? '' : ' is-missing'}`}>
                      <div className="dest-icon">{r.target ? <FolderInput size={18} /> : <AlertTriangle size={18} />}</div>
                      <div className="dest-paths">
                        <div className="path dest-target selectable">{r.target ?? 'Choose a folder for these saves'}</div>
                        {!r.target && (
                          <div className="path faint dest-template" title={r.original}>
                            {r.template}
                          </div>
                        )}
                      </div>
                      <Button size="sm" variant={r.target ? 'ghost' : 'secondary'} onClick={() => chooseFolder(i)} loading={loading}>
                        {r.target ? 'Change…' : 'Choose folder…'}
                      </Button>
                    </div>
                  ))}
                </div>
                {plan.items.some((i) => i.targetRel !== i.rel) && (
                  <div className="callout callout-info">
                    <Monitor size={16} />
                    <span>Steam saves from another account will be placed under this PC's Steam account.</span>
                  </div>
                )}
                {restore?.from && (
                  <div className="callout callout-warning">
                    <AlertTriangle size={16} />
                    <span>{otherSaveWarning(restore.from.save, restore.from.playing)}</span>
                  </div>
                )}
                {counts.newer > 0 && (
                  <div className="callout callout-warning">
                    <AlertTriangle size={16} />
                    <span>
                      {plural(counts.newer, 'file')} on this PC {counts.newer === 1 ? 'is' : 'are'} newer than the backup. Restoring takes you back to the older
                      progress.
                    </span>
                  </div>
                )}
                {!missing && <PlanTable plan={plan} />}
                {counts.nothing && !missing && <p className="muted">Your save is already exactly like this backup.</p>}
                <div className="review-options">
                  {plan.extras.length > 0 && (
                    <Switch
                      id="clear-extras"
                      checked={plan.clearExtras}
                      onChange={(clearExtras) => setPlan({ ...plan, clearExtras })}
                      label={`Remove ${plural(plan.extras.length, 'newer file')} the backup doesn't have`}
                      hint="So your save is exactly as it was then. Off keeps them next to the restored files, which some games mix up."
                    />
                  )}
                  {mustKeep ? (
                    <p className="settings-note">Your current files are backed up first and kept for 30 days, so you can undo this.</p>
                  ) : (
                    <Switch
                      id="safety"
                      checked={safety}
                      onChange={setSafety}
                      label="Back up the current files first"
                      hint="Nothing will be replaced, so this is optional."
                    />
                  )}
                </div>
              </div>
            ))}

          {step === 'running' && (
            <div className="running">
              <div className="running-label">
                <span>Restoring {plan?.game.title}</span>
                <span className="tabular faint">{progress?.op === 'restore' ? `${progress.done} / ${progress.total}` : ''}</span>
              </div>
              <span className="faint">Backing up the current files, then writing each file safely. Don't start the game yet.</span>
            </div>
          )}

          {step === 'done' && outcome && (
            <div className="done">
              {outcome.failed ? (
                <>
                  <XCircle size={48} className="tone-danger" />
                  <h3>{outcome.putBack ? 'The backup was not restored' : 'The restore stopped halfway'}</h3>
                  <p className="muted">{errorText(outcome.failed)}</p>
                  <p className="muted">
                    {outcome.putBack
                      ? 'Your files are back as they were.'
                      : `${plural(outcome.written, 'file')} written before it stopped. ${outcome.safetyBackup ? 'Undo puts your previous saves back.' : ''}`}
                  </p>
                </>
              ) : (
                <>
                  <SuccessMark />
                  <h3>{plan?.game.title} restored</h3>
                  <p className="muted">
                    {plural(outcome.written, 'file')} written{outcome.removed ? `, ${outcome.removed} removed` : ''}
                    {outcome.skipped ? `, ${outcome.skipped} already the same` : ''}.
                    {outcome.safetyBackup ? ' Your previous saves are kept as a backup for 30 days.' : ''}
                  </p>
                </>
              )}
            </div>
          )}
        </motion.div>
      </AnimatePresence>
    </Dialog>
  );
}
