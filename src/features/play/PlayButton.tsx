import { useEffect, useState } from 'react';
import { Play, Square } from 'lucide-react';
import type { GameView } from '../../api';
import { useApp } from '../../app/store';
import { Button } from '../../components/Button';
import { errorText } from '../../lib/errors';
import { canPlay, playLabel, PLAY_WAIT_MS } from './play';
import { ProgramPicker } from './ProgramPicker';

/**
 * Play and Stop for one game: `run` starts the game, or stops it while it runs (after a
 * confirmation). Render `picker` once: it asks which program to start when that's unclear.
 */
export function usePlay(game: GameView | null) {
  const { api, toast, refresh, confirm } = useApp();
  const [starting, setStarting] = useState(false);
  const [busy, setBusy] = useState(false);
  const [candidates, setCandidates] = useState<string[] | null>(null);

  // Starting ends when the game shows up, or after the wait.
  const running = game?.running ?? false;
  useEffect(() => {
    if (!starting) return;
    if (running) return setStarting(false);
    const t = window.setTimeout(() => setStarting(false), PLAY_WAIT_MS);
    return () => window.clearTimeout(t);
  }, [starting, running]);
  // Another game picked (console mode moves along a row): forget this one's start.
  useEffect(() => setStarting(false), [game?.key]);

  const play = async (program: string | null = null) => {
    if (!game) return;
    setBusy(true);
    try {
      const r = await api.playGame(game.key, program);
      if (r.kind === 'pick') setCandidates(r.candidates);
      else if (r.kind === 'review') toast({ tone: 'danger', title: `${game.title} wasn't started`, detail: r.message });
      else {
        setStarting(true);
        refresh();
      }
    } catch (e) {
      toast({ tone: 'danger', title: `Couldn't start ${game.title}`, detail: errorText(e) });
    } finally {
      setBusy(false);
    }
  };

  const stop = async () => {
    if (!game) return;
    const ok = await confirm({
      title: `Stop ${game.title}?`,
      body: `${game.title} is closed right away, like ending it in Task Manager. Progress the game hasn't saved yet is lost. What it saved is kept in ${game.activeSave}.`,
      confirmLabel: 'Stop',
      danger: true,
    });
    if (!ok) return;
    setBusy(true);
    try {
      await api.stopGame(game.key);
      toast({ tone: 'info', title: `Stopping ${game.title}`, detail: 'Its progress is stored once it has closed.' });
    } catch (e) {
      toast({ tone: 'danger', title: `Couldn't stop ${game.title}`, detail: errorText(e) });
    } finally {
      setBusy(false);
    }
  };

  const pick = (program: string) => {
    setCandidates(null);
    play(program);
  };

  return {
    label: game ? playLabel(game, starting) : 'Play',
    busy,
    /** Waiting for the game to show up: nothing to press. */
    waiting: starting && !running,
    run: () => (running ? stop() : play()),
    picker: game && <ProgramPicker game={game} candidates={candidates} open={candidates !== null} onClose={() => setCandidates(null)} onPick={pick} />,
  };
}

/** Start the game with the save being played; while it runs, the button stops it. */
export function PlayButton({ game, primary = false }: { game: GameView; primary?: boolean }) {
  const p = usePlay(game);
  if (!canPlay(game)) return null;
  return (
    <>
      <Button
        variant={primary ? 'primary' : 'secondary'}
        icon={game.running ? <Square size={14} fill="currentColor" /> : <Play size={16} />}
        onClick={p.run}
        loading={p.busy}
        disabled={p.waiting}
        aria-live="polite"
      >
        {p.label}
      </Button>
      {p.picker}
    </>
  );
}

/** Pick again which program Play starts (games started from their folder). */
export function ChangeProgram({ game }: { game: GameView }) {
  const { api, toast } = useApp();
  const [open, setOpen] = useState(false);
  if (game.launch !== 'program' || game.running) return null;
  const pick = async (program: string) => {
    setOpen(false);
    try {
      await api.setProgram(game.key, program);
      toast({ tone: 'success', title: 'Program saved', detail: `Play starts ${program.split(/[\\/]/).pop()}.` });
    } catch (e) {
      toast({ tone: 'danger', title: "Couldn't save the program", detail: errorText(e) });
    }
  };
  return (
    <>
      <button className="play-change" onClick={() => setOpen(true)}>
        Change program
      </button>
      <ProgramPicker game={game} candidates={null} open={open} onClose={() => setOpen(false)} onPick={pick} />
    </>
  );
}
