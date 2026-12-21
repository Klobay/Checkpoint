import { Camera, FolderOpen } from 'lucide-react';
import type { GameView } from '../../api';
import { useApp } from '../../app/store';
import { Button } from '../../components/Button';
import { errorText } from '../../lib/errors';
import { formatRelative } from '../../lib/format';
import { useScreenshots } from './useScreenshots';

export function ScreenshotsPanel({ game }: { game: GameView }) {
  const { api, toast } = useApp();
  const { shots } = useScreenshots(game.key);
  const openFolder = async (path?: string) => {
    try {
      await api.openPath(path ?? (await api.screenshotsFolder(game.key)));
    } catch (e) {
      toast({ tone: 'danger', title: "Couldn't open the screenshots folder", detail: errorText(e) });
    }
  };
  if (!shots || shots.length === 0) return null;
  return (
    <section className="shots">
      <div className="shots-head">
        <h2 className="section-label">
          <Camera size={14} /> Screenshots
        </h2>
        <Button size="sm" variant="ghost" icon={<FolderOpen size={14} />} onClick={() => openFolder()}>
          Open folder
        </Button>
      </div>
      <div className="shots-grid">
        {shots.map((s) => (
          <button key={s.name} className="shot" onClick={() => openFolder(s.path)} title={`Taken ${formatRelative(s.taken)}`}>
            <img src={api.screenshotUrl(game.key, s.name, true)} alt={`Screenshot of ${game.title}, taken ${formatRelative(s.taken)}`} loading="lazy" draggable={false} />
          </button>
        ))}
      </div>
    </section>
  );
}
