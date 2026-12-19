import { useState } from 'react';
import { CLOSE_FIRST } from '../play/play';
import { Plus } from 'lucide-react';
import { useApp } from '../../app/store';
import type { GameView, SaveView } from '../../api';
import { Button } from '../../components/Button';
import { plural } from '../../lib/format';
import { switchMessage } from '../../lib/saves';
import { useBackups } from '../backups/useBackups';
import { useSaves } from './useSaves';
import { SaveCard } from './SaveCard';
import { AddSaveDialog } from './AddSaveDialog';
import { ReviewBanner } from './ReviewBanner';
import { errorText } from '../../lib/errors';

export function SavesPanel({ game }: { game: GameView }) {
  const { api, confirm, toast, refresh } = useApp();
  const { saves, reload } = useSaves(game.key);
  const { list } = useBackups(game.key);
  const [expanded, setExpanded] = useState<string | null>(null);
  const [switching, setSwitching] = useState<string | null>(null);
  const [adding, setAdding] = useState(false);

  const fail = (title: string) => (e: unknown) => toast({ tone: 'danger', title, detail: errorText(e) });

  const doSwitch = async (to: SaveView, from: SaveView, undo = false) => {
    setSwitching(to.id);
    try {
      await api.switchSave(game.key, to.id);
      await refresh();
      reload();
      toast({
        tone: 'success',
        title: undo ? `Back on ${to.name}` : `Now playing ${to.name}`,
        detail: undo ? 'The switch was undone.' : `Your progress in ${from.name} is kept.`,
        action: undo ? undefined : { label: 'Undo', run: () => doSwitch(from, to, true) },
      });
    } catch (e) {
      fail(`Couldn't switch ${game.title}`)(e);
    } finally {
      setSwitching(null);
    }
  };

  const askSwitch = async (to: SaveView) => {
    const from = saves?.find((s) => s.active);
    if (!from) return;
    const ok = await confirm({
      title: `Switch to ${to.name}?`,
      body: switchMessage(game, from.name, to.name),
      confirmLabel: 'Switch',
    });
    if (ok) doSwitch(to, from);
  };

  const rename = (s: SaveView, name: string) => api.renameSave(game.key, s.id, name).then(() => (reload(), refresh()), fail("Couldn't rename the save"));

  const remove = async (s: SaveView) => {
    const ok = await confirm({
      title: `Delete ${s.name}?`,
      body: `${s.name} and its ${plural(s.versions, 'version')} are removed from history. The save you are playing is not touched.`,
      confirmLabel: 'Delete save',
      danger: true,
    });
    if (!ok) return;
    api.deleteSave(game.key, s.id).then(() => (reload(), refresh()), fail("Couldn't delete the save"));
  };

  return (
    <div className="detail-versions saves">
      <div className="versions-head">
        <h3 className="section-label">Saves</h3>
        <Button size="sm" variant="ghost" icon={<Plus size={14} />} onClick={() => setAdding(true)} disabled={game.status === 'noSaves' && !game.backupCount}>
          Add save
        </Button>
      </div>
      {saves === null ? (
        <div className="versions-skeleton" aria-hidden="true">
          {[0, 1].map((i) => (
            <div key={i} className="skeleton-row" />
          ))}
        </div>
      ) : (
        <div className="saves-list">
          {game.status === 'needsReview' && <ReviewBanner game={game} saves={saves} onResolved={reload} />}
          {!game.canSwitch && saves.length > 1 && (
            <p className="saves-tip faint">
              Switching isn't available for Xbox app games: Windows keeps their saves in a protected place that Checkpoint can't swap safely. Backups still
              work.
            </p>
          )}
          {saves.map((s) => (
            <SaveCard
              key={s.id}
              save={s}
              history={(list ?? []).filter((b) => b.slot === s.id)}
              expanded={expanded === s.id}
              switching={switching === s.id}
              disabled={switching !== null || game.status === 'needsReview' || game.running}
              disabledReason={game.running ? CLOSE_FIRST : undefined}
              canSwitch={game.canSwitch}
              onToggle={() => setExpanded((x) => (x === s.id ? null : s.id))}
              onSwitch={() => askSwitch(s)}
              onRename={(n) => rename(s, n)}
              onDelete={() => remove(s)}
            />
          ))}
          {saves.length === 1 && (
            <p className="saves-tip faint">Keep another save, like one from the middle of the game, and switch to it whenever you want.</p>
          )}
        </div>
      )}
      <AddSaveDialog game={game} open={adding} onClose={() => setAdding(false)} onAdded={() => (reload(), refresh())} />
    </div>
  );
}
