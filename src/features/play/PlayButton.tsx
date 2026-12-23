import { useEffect, useState } from 'react';
import { Play, Square } from 'lucide-react';
import type { GameView } from '../../api';
import { useApp } from '../../app/store';
import { Button } from '../../components/Button';
import { errorText } from '../../lib/errors';
import { canPlay, playLabel, PLAY_WAIT_MS } from './play';
import { ProgramPicker } from './ProgramPicker';

/** When to stop waiting for each game that was just started, for every Play button at once. */
const startingKeys = new Map<string, number>();
const isStarting = (key: string | undefined) => !!key && (startingKeys.get(key) ?? 0) > Date.now();

/**
 * Play and Stop for one game: `run` starts the game, or stops it while it runs (after a
 * confirmation). Render `picker` once: it asks which program to start when that's unclear.
 */
export function usePlay(game: GameView | null, onStarted?: () => void) {
  const { api, toast, refresh, confirm } = useApp();
  const [starting, setStartingState] = useState(() => isStarting(game?.key));
  const setStarting = (on: boolean) => {
    if (game) {
      if (on) startingKeys.set(game.key, Date.now() + PLAY_WAIT_MS);
      else startingKeys.delete(game.key);
    }
    setStartingState(on);
  };
  const [busy, setBusy] = useState(false);
  const [candidates, setCandidates] = useState<string[] | null>(null);

  // Starting ends when the game shows up, or after the wait.
  const running = game?.running ?? false;
  useEffect(() => {
    if (!starting) return;
    if (running) {
      if (game) startingKeys.delete(game.key);
      setStartingState(false);
      return;
    }
    const left = Math.max(0, (game ? (startingKeys.get(game.key) ?? 0) : 0) - Date.now());
    const t = window.setTimeout(() => {
      if (game) startingKeys.delete(game.key);
      setStartingState(false);
    }, left);
    return () => window.clearTimeout(t);
  }, [starting, running, game]);
  useEffect(() => setStartingState(isStarting(game?.key)), [game?.key]);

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
        onStarted?.();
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
    label: game ? playLabel(game, starting || busy) : 'Play',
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
        icon={game.running ? <Square size={14} fill="currentColor" /> : <Play size={15} fill="currentColor" />}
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

/** "Change program…" for games started from a program: `open()` shows the picker, render `picker` once. */
export function useChangeProgram(game: GameView) {
  const { api, toast } = useApp();
  const [open, setOpen] = useState(false);
  const pick = async (program: string) => {
    setOpen(false);
    try {
      await api.setProgram(game.key, program);
      toast({ tone: 'success', title: 'Program saved', detail: `Play starts ${program.split(/[\\/]/).pop()}.` });
    } catch (e) {
      toast({ tone: 'danger', title: "Couldn't save the program", detail: errorText(e) });
    }
  };
  return {
    open: () => setOpen(true),
    picker: <ProgramPicker game={game} candidates={null} open={open} onClose={() => setOpen(false)} onPick={pick} />,
  };
}
