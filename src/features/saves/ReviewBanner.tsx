import { useState } from 'react';
import { TriangleAlert } from 'lucide-react';
import { useApp } from '../../app/store';
import type { GameView, ReviewChoice, SaveView } from '../../api';
import { Button } from '../../components/Button';
import { errorText } from '../../lib/errors';

/**
 * The save folder changed after a switch, but the game hasn't run since: the files
 * probably came from a cloud sync or another PC. Ask where they belong.
 */
export function ReviewBanner({ game, saves, onResolved }: { game: GameView; saves: SaveView[]; onResolved(): void }) {
  const { api, toast, refresh } = useApp();
  const [busy, setBusy] = useState(false);
  const [naming, setNaming] = useState(false);
  const [name, setName] = useState('');
  const active = saves.find((s) => s.active);

  const choose = async (choice: ReviewChoice) => {
    setBusy(true);
    try {
      const kept = await api.resolveReview(game.key, choice);
      await refresh();
      onResolved();
      toast({ tone: 'success', title: `Kept as ${kept}`, detail: `You're now playing ${kept}.` });
    } catch (e) {
      toast({ tone: 'danger', title: "Couldn't keep the files", detail: errorText(e) });
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="callout callout-warning folder-review" role="alert">
      <TriangleAlert size={16} />
      <div className="folder-review-body">
        <strong>Which save is in the folder now?</strong>
        <p>
          The save folder changed after you switched{active ? ` to ${active.name}` : ''}, but {game.title} hasn't run since.
          The files probably came from Steam Cloud or another PC. Nothing was overwritten. Choose where to keep them; the
          save you pick keeps its earlier versions in its history.
        </p>
        {naming ? (
          <form
            className="folder-review-new"
            onSubmit={(e) => {
              e.preventDefault();
              choose({ kind: 'new', name });
            }}
          >
            <input
              className="input"
              aria-label="Name for the new save"
              autoFocus
              value={name}
              maxLength={60}
              autoComplete="off"
              placeholder="e.g. From Steam Deck"
              onChange={(e) => setName(e.target.value)}
            />
            <Button size="sm" variant="primary" type="submit" loading={busy} disabled={!name.trim()}>
              Keep
            </Button>
            <Button size="sm" variant="ghost" type="button" onClick={() => setNaming(false)} disabled={busy}>
              Cancel
            </Button>
          </form>
        ) : (
          <div className="folder-review-choices">
            {saves.map((s) => (
              <Button key={s.id} size="sm" disabled={busy} onClick={() => choose({ kind: 'save', id: s.id })}>
                It's {s.name}
              </Button>
            ))}
            <Button size="sm" variant="ghost" disabled={busy} onClick={() => setNaming(true)}>
              Keep as a new save
            </Button>
          </div>
        )}
      </div>
    </div>
  );
}
