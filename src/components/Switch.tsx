interface Props {
  checked: boolean;
  onChange(v: boolean): void;
  disabled?: boolean;
  label: string;
  hint?: string;
  id?: string;
}

export function Switch({ checked, onChange, disabled, label, hint, id }: Props) {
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
        className={`switch${checked ? ' is-on' : ''}`}
        onClick={() => onChange(!checked)}
      >
        <span className="switch-thumb" />
      </button>
    </label>
  );
}
