import { useEffect, useRef, useState } from 'react';
import { Keyboard } from 'lucide-react';
import { shortcutFromEvent } from '../../lib/overlaySettings';

export function ShortcutField({ value, onChange, disabled }: { value: string; onChange(v: string): void; disabled?: boolean }) {
  const [recording, setRecording] = useState(false);
  const [note, setNote] = useState<string | null>(null);
  const button = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    if (!recording) return;
    const onKey = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.key === 'Escape') {
        setRecording(false);
        setNote(null);
        return;
      }
      if (['Shift', 'Control', 'Alt', 'Meta'].includes(e.key)) return;
      const next = shortcutFromEvent(e);
      if (!next) {
        setNote('Add Ctrl, Alt or Shift, or use a key from F1 to F24.');
        return;
      }
      setRecording(false);
      setNote(null);
      onChange(next);
    };
    window.addEventListener('keydown', onKey, true);
    return () => window.removeEventListener('keydown', onKey, true);
  }, [recording, onChange]);

  return (
    <div className="shortcut-field">
      <button
        ref={button}
        type="button"
        className={`shortcut-btn${recording ? ' is-recording' : ''}`}
        onClick={() => {
          setNote(null);
          setRecording((r) => !r);
        }}
        onBlur={() => setRecording(false)}
        disabled={disabled}
        aria-label={recording ? 'Press the new shortcut' : `Overlay shortcut: ${value}. Change it`}
      >
        <Keyboard size={15} />
        {recording ? (
          <span className="faint">Press keys…</span>
        ) : (
          value.split('+').map((k, i) => (
            <kbd key={`${k}-${i}`} className="shortcut-key">
              {k}
            </kbd>
          ))
        )}
      </button>
      {note && <span className="field-hint shortcut-note">{note}</span>}
    </div>
  );
}
