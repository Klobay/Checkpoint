import { useState } from 'react';
import { AnimatePresence, motion } from 'motion/react';
import { Check, ChevronDown, FolderOpen, X } from 'lucide-react';
import { useApp } from '../../app/store';
import type { GameView, SaveSuggestion } from '../../api';
import { Button } from '../../components/Button';
import { formatBytes, formatRelative, plural } from '../../lib/format';
import { errorText } from '../../lib/errors';
import { dur, ease } from '../../lib/motion';

const REASON_TEXT: Record<SaveSuggestion['reason'], string> = {
  steam: 'Steam Cloud syncs these files',
  played: 'Changed while you played',
  name: 'Named like the game',
};

/** Short status for the "Where are the saves?" row. */
export function locationStatus(game: Pick<GameView, 'roots' | 'suggestions'>): string {
  if (game.roots.length > 0) return `Found · ${plural(game.roots.length, 'folder')}`;
  return game.suggestions.length > 0 ? 'Maybe found · check' : 'Not found yet';
}

/** "12 files · 3.4 MB · changed 2 h ago" for a suggested folder. */
export function suggestionLine(s: SaveSuggestion, now = Date.now()): string {
  const parts = [plural(s.fileCount, 'file'), formatBytes(s.size)];
  if (s.lastModified) parts.push(`changed ${formatRelative(s.lastModified, now)}`);
  return parts.join(' · ');
}

/** One collapsed row that answers "Where are the saves?" and opens to the folders, or to folders to confirm. */
export function SaveLocations({ game }: { game: GameView }) {
  const { api, refresh, toast } = useApp();
  const found = game.roots.length > 0;
  const suggesting = !found && game.suggestions.length > 0;
  const [open, setOpen] = useState(suggesting);
  const [busy, setBusy] = useState<string | null>(null);
  const canOpen = found || suggesting;

  const answer = async (path: string, use: boolean) => {
    setBusy(path);
    try {
      if (use) {
        await api.useSaveFolder(game.key, path);
        toast({ tone: 'success', title: 'Save folder added', detail: `${game.title} is backed up from there now.` });
      } else {
        await api.rejectSaveFolder(game.key, path);
      }
      await refresh();
    } catch (e) {
      toast({ tone: 'danger', title: "Couldn't change the save folders", detail: errorText(e) });
    } finally {
      setBusy(null);
    }
  };

  return (
    <div className="locations">
      <button type="button" className="locations-toggle" aria-expanded={open && canOpen} disabled={!canOpen} onClick={() => setOpen((o) => !o)}>
        <span className="locations-title">Where are the saves?</span>
        <span className={`locations-status${found ? '' : suggesting ? ' is-asking' : ' faint'}`}>{locationStatus(game)}</span>
        {canOpen && <ChevronDown size={14} className={`chevron${open ? ' is-open' : ''}`} />}
      </button>
      <AnimatePresence initial={false}>
        {open && canOpen && (
          <motion.div
            className="locations-list"
            initial={{ height: 0, opacity: 0 }}
            animate={{ height: 'auto', opacity: 1, transition: { duration: dur.slow, ease } }}
            exit={{ height: 0, opacity: 0, transition: { duration: dur.med, ease } }}
          >
            <div className="locations-inner">
              {found ? (
                <>
                  {game.roots.map((r) => (
                    <div className="location" key={r.path}>
                      <span className="path selectable location-path" title={r.template}>
                        {r.path}
                      </span>
                      <Button size="sm" variant="ghost" label="Open folder" icon={<FolderOpen size={14} />} onClick={() => api.openPath(r.path)} />
                    </div>
                  ))}
                  {game.registryKeys.length > 0 && <div className="faint location-note">Also includes {plural(game.registryKeys.length, 'registry key')}.</div>}
                </>
              ) : (
                <>
                  <div className="faint location-note">Is one of these where {game.title} saves? Checkpoint backs up the folder you pick.</div>
                  {game.suggestions.map((s) => (
                    <div className="suggestion" key={s.path}>
                      <div className="suggestion-text">
                        <span className="path selectable location-path">{s.path}</span>
                        <span className="suggestion-line">
                          {suggestionLine(s)} · <span className="faint">{REASON_TEXT[s.reason]}</span>
                        </span>
                      </div>
                      <div className="suggestion-actions">
                        <Button size="sm" variant="ghost" label="Open folder" icon={<FolderOpen size={14} />} onClick={() => api.openPath(s.path)} />
                        <Button size="sm" variant="ghost" icon={<X size={14} />} disabled={busy !== null} onClick={() => answer(s.path, false)}>
                          Not this one
                        </Button>
                        <Button
                          size="sm"
                          icon={<Check size={14} />}
                          loading={busy === s.path}
                          disabled={busy !== null && busy !== s.path}
                          onClick={() => answer(s.path, true)}
                        >
                          Use this folder
                        </Button>
                      </div>
                    </div>
                  ))}
                </>
              )}
            </div>
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}
