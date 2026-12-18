import { useEffect, useRef, useState } from 'react';
import { FolderPlus, X } from 'lucide-react';
import { AnimatePresence, motion } from 'motion/react';
import { menuMotion } from '../../lib/menu';
import { useApp } from '../../app/store';
import { Dialog } from '../../components/Dialog';
import { Button } from '../../components/Button';
import { errorText } from '../../lib/errors';

export function AddGameDialog() {
  const { addGame, openAddGame, api, toast, select, navigate } = useApp();
  const [title, setTitle] = useState('');
  const [dirs, setDirs] = useState<string[]>([]);
  const [install, setInstall] = useState<string | null>(null);
  const [suggestions, setSuggestions] = useState<string[]>([]);
  const [active, setActive] = useState(-1);
  const [saving, setSaving] = useState(false);
  const attach = !!addGame?.key;
  const req = useRef(0);

  useEffect(() => {
    if (!addGame) return;
    setTitle(addGame.title ?? '');
    setDirs([]);
    setInstall(null);
    setSuggestions([]);
  }, [addGame]);

  useEffect(() => {
    if (attach || title.trim().length < 2) {
      setSuggestions([]);
      return;
    }
    const id = ++req.current;
    const t = window.setTimeout(() => {
      api.searchManifest(title).then((s) => id === req.current && setSuggestions(s.filter((x) => x !== title)));
    }, 120);
    return () => window.clearTimeout(t);
  }, [title, api, attach]);

  const close = () => openAddGame(null);
  const addDir = async () => {
    const d = await api.pickFolder('Choose the folder with the save files');
    if (d && !dirs.includes(d)) setDirs([...dirs, d]);
  };
  const pickInstall = async () => {
    const d = await api.pickFolder('Choose the game’s install folder');
    if (d) setInstall(d);
  };

  const submit = async () => {
    setSaving(true);
    try {
      await api.addCustomGame(title.trim(), dirs, install, addGame?.key ?? null);
      toast({ tone: 'success', title: attach ? 'Save folder added' : `${title.trim()} added`, detail: 'Back it up from the library whenever you like.' });
      close();
      navigate('library');
      if (addGame?.key) select(addGame.key);
    } catch (e) {
      toast({ tone: 'danger', title: 'Could not add the game', detail: errorText(e) });
    } finally {
      setSaving(false);
    }
  };

  return (
    <Dialog
      open={!!addGame}
      onClose={close}
      title={attach ? `Add a save folder to ${addGame?.title}` : 'Add a game'}
      marker="MANUAL"
      width={560}
      footer={
        <>
          <Button variant="ghost" onClick={close}>
            Cancel
          </Button>
          <Button variant="primary" onClick={submit} loading={saving} disabled={!title.trim() || dirs.length === 0}>
            {attach ? 'Add folder' : 'Add game'}
          </Button>
        </>
      }
    >
      <form
        className="form"
        onSubmit={(e) => {
          e.preventDefault();
          if (title.trim() && dirs.length) submit();
        }}
      >
        {!attach && (
          <div className="field combo">
            <label className="field-label" htmlFor="game-name">
              Game name
            </label>
            <input
              id="game-name"
              data-autofocus
              className="input"
              value={title}
              autoComplete="off"
              placeholder="e.g. Signal Drift"
              onChange={(e) => {
                setTitle(e.target.value);
                setActive(-1);
              }}
              onKeyDown={(e) => {
                if (!suggestions.length) return;
                if (e.key === 'ArrowDown') {
                  e.preventDefault();
                  setActive((a) => Math.min(suggestions.length - 1, a + 1));
                } else if (e.key === 'ArrowUp') {
                  e.preventDefault();
                  setActive((a) => Math.max(-1, a - 1));
                } else if (e.key === 'Enter' && active >= 0) {
                  e.preventDefault();
                  setTitle(suggestions[active]);
                  setSuggestions([]);
                }
              }}
              role="combobox"
              aria-expanded={suggestions.length > 0}
              aria-controls="game-suggestions"
              aria-activedescendant={active >= 0 ? `sugg-${active}` : undefined}
            />
            <AnimatePresence>
            {suggestions.length > 0 && (
              // Grows out of the name field, where the typing is.
              <motion.ul className="suggestions" id="game-suggestions" role="listbox" style={{ transformOrigin: '28px -8px' }} {...menuMotion}>
                {suggestions.map((s, i) => (
                  <li
                    key={s}
                    id={`sugg-${i}`}
                    role="option"
                    aria-selected={i === active}
                    className={i === active ? 'is-active' : ''}
                    onMouseDown={(e) => {
                      e.preventDefault();
                      setTitle(s);
                      setSuggestions([]);
                    }}
                  >
                    {s}
                    <span className="faint">Known game</span>
                  </li>
                ))}
              </motion.ul>
            )}
            </AnimatePresence>
            <span className="field-hint">Picking a known game links the backups to it, so restores on another PC find it.</span>
          </div>
        )}

        <div className="field">
          <span className="field-label">Save folders</span>
          {dirs.map((d) => (
            <div className="path-row" key={d}>
              <span className="mono selectable truncate">{d}</span>
              <Button size="sm" variant="ghost" label="Remove" icon={<X size={14} />} onClick={() => setDirs(dirs.filter((x) => x !== d))} />
            </div>
          ))}
          <Button size="sm" icon={<FolderPlus size={14} />} onClick={addDir} type="button">
            {dirs.length ? 'Add another folder…' : 'Choose folder…'}
          </Button>
          <span className="field-hint">Everything inside these folders is backed up.</span>
        </div>

        {!attach && (
          <div className="field">
            <span className="field-label">Install folder (optional)</span>
            {install ? (
              <div className="path-row">
                <span className="mono selectable truncate">{install}</span>
                <Button size="sm" variant="ghost" label="Clear" icon={<X size={14} />} onClick={() => setInstall(null)} />
              </div>
            ) : (
              <Button size="sm" onClick={pickInstall} type="button">
                Choose folder…
              </Button>
            )}
            <span className="field-hint">Lets restores find save folders that live inside the game’s own folder.</span>
          </div>
        )}
      </form>
    </Dialog>
  );
}
