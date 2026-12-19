import { useEffect, useState } from 'react';
import type { GameView } from '../../api';
import { useApp } from '../../app/store';
import { Dialog } from '../../components/Dialog';
import { Button } from '../../components/Button';
import { errorText } from '../../lib/errors';

interface Props {
  game: GameView;
  /** Programs to choose from; loaded from the game's folder when not given. */
  candidates: string[] | null;
  open: boolean;
  onClose(): void;
  /** The user chose `program`. */
  onPick(program: string): void;
}

const fileName = (p: string) => p.split(/[\\/]/).pop() ?? p;
/** Where a program sits, for telling programs with the same name apart. */
const folderOf = (rel: string) => {
  const parts = rel.split(/[\\/]/);
  return parts.length > 1 ? `In ${parts.slice(0, -1).join('\\')}` : "In the game's folder";
};

/** Which program in the game's folder Play starts. */
export function ProgramPicker({ game, candidates, open, onClose, onPick }: Props) {
  const { api } = useApp();
  const [list, setList] = useState<string[] | null>(candidates);
  const [current, setCurrent] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!open) return;
    setError(null);
    api.chosenProgram(game.key).then(setCurrent, () => setCurrent(null));
    if (candidates) setList(candidates);
    else {
      setList(null);
      api.programCandidates(game.key).then(setList, (e) => setError(errorText(e)));
    }
  }, [open, candidates, api, game.key]);

  const relative = (p: string) => (game.installDir && p.startsWith(game.installDir) ? p.slice(game.installDir.length).replace(/^[\\/]/, '') : p);

  return (
    <Dialog
      open={open}
      onClose={onClose}
      title={`Which program starts ${game.title}?`}
      marker="PLAY"
      width={520}
      footer={
        <Button variant="ghost" onClick={onClose}>
          Cancel
        </Button>
      }
    >
      <p className="field-hint">Checkpoint found more than one program in the game's folder. Pick the game itself; Checkpoint remembers it.</p>
      {error && (
        <div className="callout callout-danger" role="alert">
          <span>{error}</span>
        </div>
      )}
      {list && list.length === 0 && <p className="faint">No programs were found in the game's folder.</p>}
      <div className="program-options">
        {(list ?? []).map((p, i) => (
          <button key={p} className={`program-option${p === current ? ' is-current' : ''}`} data-autofocus={i === 0 || undefined} onClick={() => onPick(p)}>
            <strong>{fileName(p)}</strong>
            <span>{folderOf(relative(p))}</span>
          </button>
        ))}
      </div>
    </Dialog>
  );
}
