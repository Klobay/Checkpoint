import { useEffect, useState } from 'react';
import { FileArchive, Files, FolderOpen, X } from 'lucide-react';
import { useApp } from '../../app/store';
import type { GameView, SaveSource } from '../../api';
import { Dialog } from '../../components/Dialog';
import { Button } from '../../components/Button';
import { Segmented } from '../../components/Segmented';
import { errorText } from '../../lib/errors';

type Kind = SaveSource['kind'];

const HINT: Record<Kind, string> = {
  current: "Copies what is in the save folder now under a new name. The save you're playing stays as it is.",
  files: 'Pick a copy of the save you kept somewhere, like ER0000.sl2. Checkpoint puts each file where the game expects it.',
  archive: 'Adds a backup made with Checkpoint, on this PC or another one.',
};

export function AddSaveDialog({ game, open, onClose, onAdded }: { game: GameView; open: boolean; onClose(): void; onAdded(name: string): void }) {
  const { api, toast } = useApp();
  const [name, setName] = useState('');
  const [kind, setKind] = useState<Kind>(game.fileCount > 0 ? 'files' : 'archive');
  const [paths, setPaths] = useState<string[]>([]);
  const [archive, setArchive] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!open) return;
    setName('');
    setPaths([]);
    setArchive(null);
    setError(null);
    setKind(game.fileCount > 0 ? 'files' : 'archive');
  }, [open, game.fileCount]);

  const source: SaveSource | null =
    kind === 'current' ? { kind } : kind === 'files' ? (paths.length ? { kind, paths } : null) : archive ? { kind, path: archive } : null;
  const ready = !!name.trim() && !!source;

  const addFiles = async () => {
    const picked = await api.pickFiles('Choose the save files');
    if (picked.length) setPaths((p) => [...new Set([...p, ...picked])]);
  };
  const addFolder = async () => {
    const d = await api.pickFolder('Choose the folder with the save files');
    if (d) setPaths((p) => [...new Set([...p, d])]);
  };
  const pickArchive = async () => setArchive(await api.pickArchive());

  const submit = async () => {
    if (!ready || !source) return;
    setSaving(true);
    setError(null);
    try {
      await api.createSave(game.key, name.trim(), source);
      toast({ tone: 'success', title: `${name.trim()} added`, detail: `Switch to it whenever you want to play from it.` });
      onAdded(name.trim());
      onClose();
    } catch (e) {
      setError(errorText(e));
    } finally {
      setSaving(false);
    }
  };

  const options = [
    ...(game.fileCount > 0
      ? [
          { value: 'files' as const, label: 'Files on this PC' },
          { value: 'current' as const, label: 'Copy of current' },
        ]
      : []),
    { value: 'archive' as const, label: 'Checkpoint file' },
  ];

  return (
    <Dialog
      open={open}
      onClose={onClose}
      locked={saving}
      title={`Add a save to ${game.title}`}
      width={560}
      footer={
        <>
          <Button variant="ghost" onClick={onClose} disabled={saving}>
            Cancel
          </Button>
          <Button variant="primary" onClick={submit} loading={saving} disabled={!ready}>
            Add save
          </Button>
        </>
      }
    >
      <form
        className="form"
        onSubmit={(e) => {
          e.preventDefault();
          submit();
        }}
      >
        <div className="field">
          <label className="field-label" htmlFor="save-name">
            Name
          </label>
          <input
            id="save-name"
            data-autofocus
            className="input"
            value={name}
            maxLength={60}
            autoComplete="off"
            placeholder="e.g. Mid-game, Before the final boss"
            onChange={(e) => setName(e.target.value)}
          />
        </div>
        <div className="field">
          <span className="field-label">Where the save comes from</span>
          <Segmented id="save-source" label="Where the save comes from" options={options} value={kind} onChange={setKind} />
          <p className="field-hint">{HINT[kind]}</p>
        </div>
        {kind === 'files' && (
          <div className="field">
            <div className="button-row">
              <Button size="sm" icon={<Files size={14} />} onClick={addFiles}>
                Choose files…
              </Button>
              <Button size="sm" icon={<FolderOpen size={14} />} onClick={addFolder}>
                Choose folder…
              </Button>
            </div>
            {paths.map((p) => (
              <div className="location" key={p}>
                <span className="mono location-path">{p}</span>
                <Button size="sm" variant="ghost" label="Remove" icon={<X size={14} />} onClick={() => setPaths((all) => all.filter((x) => x !== p))} />
              </div>
            ))}
          </div>
        )}
        {kind === 'archive' && (
          <div className="field">
            <div className="button-row">
              <Button size="sm" icon={<FileArchive size={14} />} onClick={pickArchive}>
                Choose file…
              </Button>
            </div>
            {archive && (
              <div className="location">
                <span className="mono location-path">{archive}</span>
              </div>
            )}
          </div>
        )}
        {error && (
          <div className="callout callout-danger" role="alert">
            <span>{error}</span>
          </div>
        )}
      </form>
    </Dialog>
  );
}
