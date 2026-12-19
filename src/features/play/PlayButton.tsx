import { useEffect, useState } from 'react';
import { Gamepad2, Play } from 'lucide-react';
import type { GameView } from '../../api';
import { useApp } from '../../app/store';
import { Button } from '../../components/Button';
import { errorText } from '../../lib/errors';
import { canPlay, playLabel, PLAY_WAIT_MS } from './play';
import { ProgramPicker } from './ProgramPicker';

/** Start the game with the save being played; shows "Playing" while it runs. */
export function PlayButton({ game }: { game: GameView }) {
  const { api, toast, refresh } = useApp();
  const [starting, setStarting] = useState(false);
  const [busy, setBusy] = useState(false);
  const [picker, setPicker] = useState<{ candidates: string[] | null; thenPlay: boolean } | null>(null);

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
      if (r.kind === 'pick') setPicker({ candidates: r.candidates, thenPlay: true });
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

  const pick = async (program: string) => {
    const thenPlay = picker?.thenPlay;
    setPicker(null);
    if (thenPlay) return play(program);
    try {
      await api.setProgram(game.key, program);
      toast({ tone: 'success', title: 'Program saved', detail: `Play starts ${program.split(/[\\/]/).pop()}.` });
    } catch (e) {
      toast({ tone: 'danger', title: "Couldn't save the program", detail: errorText(e) });
    }
  };

  const label = playLabel(game, starting);
  return (
    <>
      <Button
        icon={game.running ? <Gamepad2 size={16} /> : <Play size={16} />}
        onClick={() => play()}
        loading={busy}
        disabled={game.running || starting}
        aria-live="polite"
      >
        {label}
      </Button>
      {game.launch === 'program' && !game.running && (
        <button className="play-change" onClick={() => setPicker({ candidates: null, thenPlay: false })}>
          Change program
        </button>
      )}
      <ProgramPicker game={game} candidates={picker?.candidates ?? null} open={picker !== null} onClose={() => setPicker(null)} onPick={pick} />
    </>
  );
}
