import type { Action, Family } from './navigation';

type Face = 'a' | 'b' | 'x' | 'y';
const XBOX: Record<Face, { label: string; color: string }> = {
  a: { label: 'A', color: '#5dc21e' },
  b: { label: 'B', color: '#e2312f' },
  x: { label: 'X', color: '#2f7fe2' },
  y: { label: 'Y', color: '#f2b51d' },
};
const KEYS: Partial<Record<Action, string>> = {
  a: 'Enter',
  b: 'Esc',
  x: 'P',
  y: 'S',
  lb: 'Q',
  rb: 'E',
  menu: 'M',
  view: '/',
  lt: '[',
  rt: ']',
  left: '←',
  right: '→',
  up: '↑',
  down: '↓',
};

const PS = { lb: 'L1', rb: 'R1', lt: 'L2', rt: 'R2' };

/** PlayStation's face buttons: cross, circle, square, triangle. */
function PsShape({ face }: { face: Face }) {
  const s = { fill: 'none', strokeWidth: 2, strokeLinecap: 'round' as const };
  switch (face) {
    case 'a':
      return <path d="M7 7 L15 15 M15 7 L7 15" stroke="#7fa8ff" {...s} />;
    case 'b':
      return <circle cx="11" cy="11" r="4.5" stroke="#ff6f6f" {...s} />;
    case 'x':
      return <rect x="6.75" y="6.75" width="8.5" height="8.5" rx="0.5" stroke="#f59ad7" {...s} />;
    case 'y':
      return <path d="M11 6 L16 15 H6 Z" stroke="#4fd4b2" strokeLinejoin="round" {...s} />;
  }
}

/** The button to press for `action`, drawn like the controller (or keyboard) in use. */
export function Glyph({ action, family }: { action: Action; family: Family }) {
  if (family === 'keyboard') return <kbd className="glyph glyph-key">{KEYS[action] ?? action}</kbd>;
  if (action === 'lb' || action === 'rb' || action === 'lt' || action === 'rt') {
    const label = family === 'playstation' ? PS[action] : action.toUpperCase();
    return <span className="glyph glyph-bumper">{label}</span>;
  }
  if (action === 'view') {
    return family === 'playstation' ? (
      <span className="glyph glyph-round" role="img" aria-label="Create">
        <svg viewBox="0 0 22 22" aria-hidden="true">
          <path d="M11 6 V10 M6.5 8 L8.5 11 M15.5 8 L13.5 11" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" />
        </svg>
      </span>
    ) : (
      <span className="glyph glyph-round" role="img" aria-label="View">
        <svg viewBox="0 0 22 22" aria-hidden="true">
          <path d="M9 9 V7 H15.5 V12.5 H13 M6.5 9.5 H13 V15 H6.5 Z" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinejoin="round" />
        </svg>
      </span>
    );
  }
  if (action === 'menu') {
    return (
      <span className="glyph glyph-round" role="img" aria-label={family === 'playstation' ? 'Options' : 'Menu'}>
        <svg viewBox="0 0 22 22" aria-hidden="true">
          <path d="M7 8 H15 M7 11 H15 M7 14 H15" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" />
        </svg>
      </span>
    );
  }
  if (action === 'a' || action === 'b' || action === 'x' || action === 'y') {
    if (family === 'playstation') {
      return (
        <span className="glyph glyph-round" role="img" aria-label={{ a: 'Cross', b: 'Circle', x: 'Square', y: 'Triangle' }[action]}>
          <svg viewBox="0 0 22 22" aria-hidden="true">
            <PsShape face={action} />
          </svg>
        </span>
      );
    }
    const f = XBOX[action];
    return (
      <span className="glyph glyph-round glyph-xbox" style={{ color: f.color }}>
        {f.label}
      </span>
    );
  }
  return <span className="glyph glyph-round">{KEYS[action]}</span>;
}
