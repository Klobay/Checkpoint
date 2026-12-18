import { useEffect, useRef, useState } from 'react';
import { animate, useReducedMotion } from 'motion/react';

interface Props {
  value: number;
  format?: (n: number) => string;
}

const whole = (n: number) => String(Math.round(n));

/** A number that rolls to its new value instead of jumping. Shows the value as is on first render. */
export function CountUp({ value, format = whole }: Props) {
  const reduce = useReducedMotion();
  const [shown, setShown] = useState(value);
  const current = useRef(value);

  useEffect(() => {
    if (reduce || current.current === value) {
      current.current = value;
      setShown(value);
      return;
    }
    const c = animate(current.current, value, {
      duration: 0.5,
      ease: [0.2, 0.8, 0.2, 1],
      onUpdate: (v) => {
        current.current = v;
        setShown(v);
      },
    });
    return () => c.stop();
  }, [value, reduce]);

  return (
    <span className="count-up" aria-label={format(value)}>
      <span aria-hidden="true">{format(shown)}</span>
    </span>
  );
}
