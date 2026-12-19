import { useEffect, useState } from 'react';
import { Gamepad2, Play } from 'lucide-react';
import type { GameView } from '../../api';
import { useApp } from '../../app/store';
import { Button } from '../../components/Button';
import { errorText } from '../../lib/errors';
import { canPlay, playLabel, PLAY_WAIT_MS } from './play';
import { ProgramPicker } from './ProgramPicker';

/** Start the game with the save being played; shows "Playing" while it runs. */
export function PlayButton({ game, primary = false }: { game: GameView; primary?: boolean }) {
  const { api, toast, refresh } = useApp();
  const [starting, setStarting] = useState(false);
  const [busy, setBusy] = useState(false);
  const [picker, setPicker] = useState<string[] | null>(null);

  // Starting ends when the game shows up, or after the wait.
  useEffect(() => {
    if (!starting) return;
    if (game.running) return setStarting(false);
    const t = window.setTimeout(() => setStarting(false), PLAY_WAIT_MS);
    return () => window.clearTimeout(t);
  }, [starting, game.running]);

  if (!canPlay(game)) return null;

  const play = async (program: string | null = null) => {
    setBusy(true);
    try {
      const r = await api.playGame(game.key, program);
      if (r.kind === 'pick') setPicker(r.candidates);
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

  const pick = (program: string) => {
    setPicker(null);
    play(program);
  };

  const label = playLabel(game, starting);
  return (
    <>
      <Button
        variant={primary ? 'primary' : 'secondary'}
        icon={game.running ? <Gamepad2 size={16} /> : <Play size={16} />}
        onClick={() => play()}
        loading={busy}
        disabled={game.running || starting}
        aria-live="polite"
      >
        {label}
      </Button>
      <ProgramPicker game={game} candidates={picker} open={picker !== null} onClose={() => setPicker(null)} onPick={pick} />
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
