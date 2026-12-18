import { motion } from 'motion/react';
import { dur, ease } from '../lib/motion';

export interface SegmentOption<T extends string> {
  value: T;
  label: string;
  count?: number;
}

export function Segmented<T extends string>({
  options,
  value,
  onChange,
  label,
  id,
}: {
  options: SegmentOption<NoInfer<T>>[];
  value: T;
  onChange(v: NoInfer<T>): void;
  label: string;
  id: string;
}) {
  return (
    <div className="segmented" role="tablist" aria-label={label}>
      {options.map((o) => (
        <button
          key={o.value}
          role="tab"
          aria-selected={value === o.value}
          className={`segment${value === o.value ? ' is-active' : ''}`}
          onClick={() => onChange(o.value)}
        >
          {value === o.value && <motion.span className="segment-bg" layoutId={`seg-${id}`} transition={{ duration: dur.slow, ease }} />}
          <span>{o.label}</span>
          {o.count !== undefined && <span className="count">{o.count}</span>}
        </button>
      ))}
    </div>
  );
}
