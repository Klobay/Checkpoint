import type { Tone } from '../lib/format';

export function StatusDot({ tone }: { tone: Tone }) {
  return <span className={`dot dot-${tone}`} aria-hidden="true" />;
}

export function StatusText({ tone, children }: { tone: Tone; children: React.ReactNode }) {
  return (
    <span className={`status-text tone-${tone}`}>
      <StatusDot tone={tone} />
      {children}
    </span>
  );
}
