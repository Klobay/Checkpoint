import { useState } from 'react';

interface Props {
  checked: boolean;
  onChange(v: boolean): void;
  disabled?: boolean;
  label: string;
  hint?: string;
  id?: string;
}

export function Switch({ checked, onChange, disabled, label, hint, id }: Props) {
  // The squash plays only after the user flips it, not when the page opens.
  const [moved, setMoved] = useState(false);
  return (
    <label className={`switch-row${disabled ? ' is-disabled' : ''}`} htmlFor={id}>
      <span className="switch-text">
        <span className="switch-label">{label}</span>
        {hint && <span className="switch-hint">{hint}</span>}
      </span>
      <button
        id={id}
        type="button"
        role="switch"
        aria-checked={checked}
        disabled={disabled}
        className={`switch${checked ? ' is-on' : ''}${moved ? ' has-moved' : ''}`}
        onClick={() => {
          setMoved(true);
          onChange(!checked);
        }}
      >
        <span className="switch-thumb" />
      </button>
    </label>
  );
}
