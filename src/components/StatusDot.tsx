import { useEffect, useRef, useState } from 'react';
import type { Tone } from '../lib/format';

/** A status dot. When the status changes (say Changed → Backed up), it pulses once in its new colour. */
export function StatusDot({ tone }: { tone: Tone }) {
  const prev = useRef(tone);
  const [pulse, setPulse] = useState(0);
  useEffect(() => {
    if (prev.current !== tone) {
      prev.current = tone;
      setPulse((n) => n + 1);
    }
  }, [tone]);
  return (
    <span className={`dot dot-${tone}`} aria-hidden="true">
      {pulse > 0 && <span key={pulse} className="dot-ring" />}
    </span>
  );
}

export function StatusText({ tone, children }: { tone: Tone; children: React.ReactNode }) {
  return (
    <span className={`status-text tone-${tone}`}>
      <StatusDot tone={tone} />
      {children}
    </span>
  );
}
