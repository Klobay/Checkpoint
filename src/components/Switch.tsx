import { motion, useMotionValue, useTransform, useVelocity } from 'motion/react';

interface Props {
  checked: boolean;
  onChange(v: boolean): void;
  disabled?: boolean;
  label: string;
  hint?: string;
  id?: string;
}

const TRAVEL = 16;
// A quick spring: the thumb arrives in about 200 ms without bouncing past the end.
const SPRING = { type: 'spring', stiffness: 700, damping: 40, mass: 0.8 } as const;

export function Switch({ checked, onChange, disabled, label, hint, id }: Props) {
  // The thumb squashes with its own speed: flat while it travels, round when it stops.
  // It follows the spring, so a quick double flip or a press never makes it jump.
  const x = useMotionValue(checked ? TRAVEL : 0);
  const speed = useVelocity(x);
  const scaleX = useTransform(speed, [-1200, 0, 1200], [1.4, 1, 1.4]);
  const scaleY = useTransform(speed, [-1200, 0, 1200], [0.8, 1, 0.8]);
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
        <motion.span className="switch-thumb" style={{ x, scaleX, scaleY }} animate={{ x: checked ? TRAVEL : 0 }} transition={SPRING} initial={false}>
          <span className="switch-dot" />
        </motion.span>
      </button>
    </label>
  );
}
