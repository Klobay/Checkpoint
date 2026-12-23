import { Glyph } from './Glyph';
import { useConsole } from './consoleContext';
import type { Action } from './navigation';

export interface Hint {
  /** One button, or two that belong together. */
  action: Action | [Action, Action];
  label: string;
  /** What a keyboard has for it here, when that isn't the usual key. */
  key?: string;
  run?(): void;
}

/** The bottom bar: which button does what, drawn like the controller in use. */
export function Hints({ hints }: { hints: (Hint | false | null | undefined)[] }) {
  const { family } = useConsole();
  return (
    <footer className="console-hints">
      {hints
        .filter((h) => !!h)
        .map((h) => (
          <button key={h.label} className="console-hint" onClick={h.run} tabIndex={-1}>
            {h.key && family === 'keyboard' ? (
              <kbd className="glyph glyph-key">{h.key}</kbd>
            ) : (
              [h.action].flat().map((a) => <Glyph key={a} action={a} family={family} />)
            )}
            {h.label}
          </button>
        ))}
    </footer>
  );
}
