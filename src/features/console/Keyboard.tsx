import { useEffect, useRef, useState, type ReactNode } from 'react';
import { motion } from 'motion/react';
import { ArrowBigUp, Check, Delete, Space } from 'lucide-react';
import { dur, ease } from '../../lib/motion';
import { Hints } from './Hints';
import { useConsole } from './consoleContext';
import { ROWS, startsName, typeKey } from './typing';
import { useButtons } from './useButtons';

interface KeysProps {
  text: string;
  setText(next: string): void;
  max?: number;
  /** Names have capitals and are confirmed with a key of their own; a search has neither. */
  onDone?(): void;
  /** Enter on a real keyboard, right after typing on it. */
  onEnter?(): void;
}

/** The keys. A real keyboard types too. X deletes and Y is a space, when the screen passes them on. */
export function Keys({ text, setText, max = 60, onDone, onEnter = onDone }: KeysProps) {
  const { typing, fx } = useConsole();
  const [shift, setShift] = useState(false);
  const upper = !!onDone && (shift || startsName(text));
  const press = (key: string) => {
    const next = typeKey(text, key, max);
    fx(next === text ? 'edge' : 'move');
    setText(next);
    setShift(false);
  };

  const latest = useRef({ press, onEnter });
  latest.current = { press, onEnter };
  useEffect(() => {
    // Enter confirms what was typed; once the focus has moved since, it presses what has it.
    let typedAt: Element | null = null;
    typing.current = (key) => {
      const l = latest.current;
      if (key === 'Enter') {
        if (!typedAt || typedAt !== document.activeElement || !l.onEnter) return false;
        l.onEnter();
        return true;
      }
      l.press(key === 'Backspace' ? 'delete' : key === ' ' ? 'space' : key);
      typedAt = document.activeElement;
      return true;
    };
    return () => void (typing.current = null);
  }, [typing]);

  const cap = (c: string) => (upper ? c.toUpperCase() : c);
  return (
    <div className="console-keys">
      {ROWS.flat().map((c) => (
        <button key={c} className="console-key" onClick={() => press(cap(c))} data-nav data-first={c === 'g' || undefined} tabIndex={-1}>
          {cap(c)}
        </button>
      ))}
      {onDone && (
        <button
          className={`console-key is-wide${upper ? ' is-on' : ''}`}
          onClick={() => (fx('move'), setShift(!shift))}
          aria-label="Capital letter"
          data-nav
          tabIndex={-1}
        >
          <ArrowBigUp />
        </button>
      )}
      <button className="console-key is-space" onClick={() => press('space')} aria-label="Space" data-nav tabIndex={-1}>
        <Space />
      </button>
      <button className="console-key is-wide" onClick={() => press('delete')} aria-label="Delete" data-nav tabIndex={-1}>
        <Delete />
      </button>
      {onDone && (
        <button className="console-key is-wide is-done" onClick={onDone} aria-label="Done" data-nav tabIndex={-1}>
          <Check />
        </button>
      )}
    </div>
  );
}

interface NameProps {
  title: string;
  hint?: ReactNode;
  initial?: string;
  /** What the confirm button says. */
  confirm: string;
  onDone(name: string): void;
  onClose(): void;
}

/** Ask for a name, full screen. */
export function NameEntry({ title, hint, initial = '', confirm, onDone, onClose }: NameProps) {
  const { fx } = useConsole();
  const [text, setText] = useState(initial);
  const done = () => {
    const name = text.trim();
    if (!name) return fx('error');
    onDone(name);
  };
  const type = (key: string) => setText((t) => typeKey(t, key, 60));
  const nav = useButtons<HTMLDivElement>({ on: { b: onClose, x: () => type('delete'), y: () => type('space'), menu: done } });
  return (
    <motion.div
      className="console-name"
      role="dialog"
      aria-label={title}
      initial={{ opacity: 0 }}
      animate={{ opacity: 1, transition: { duration: dur.slow, ease } }}
      exit={{ opacity: 0, transition: { duration: dur.fast, ease } }}
      {...nav}
    >
      <div className="console-name-body">
        <h2 className="console-heading">{title}</h2>
        {hint && <p className="console-text">{hint}</p>}
        <div className="console-input" aria-live="polite">
          {text}
          <i aria-hidden="true" />
        </div>
        <Keys text={text} setText={setText} onDone={done} />
      </div>
      <Hints
        hints={[
          { action: 'menu', label: confirm, key: 'Enter', run: done },
          { action: 'x', label: 'Delete', key: 'Backspace', run: () => type('delete') },
          { action: 'y', label: 'Space', key: 'Space bar', run: () => type('space') },
          { action: 'b', label: 'Cancel', run: onClose },
        ]}
      />
    </motion.div>
  );
}
