import { describe, expect, it } from 'vitest';
import { FLAG, LOGO_SIZE, POLE, rects, waveFlag } from './logo';

describe('rects', () => {
  it('merges each row into runs of one colour', () => {
    expect(rects(['.aab', '..b.'], { a: '#a', b: '#b' })).toEqual([
      { x: 1, y: 0, w: 2, h: 1, fill: '#a' },
      { x: 3, y: 0, w: 1, h: 1, fill: '#b' },
      { x: 2, y: 1, w: 1, h: 1, fill: '#b' },
    ]);
  });
  it('fits the logo in its square', () => {
    for (const r of [...rects(POLE), ...rects(FLAG)]) {
      expect(r.x).toBeGreaterThanOrEqual(0);
      expect(r.x + r.w).toBeLessThanOrEqual(LOGO_SIZE);
      expect(r.y + r.h).toBeLessThanOrEqual(LOGO_SIZE);
    }
  });
});

describe('waveFlag', () => {
  it('moves the fly half of the flag up or down a pixel and keeps the hoist side', () => {
    const up = waveFlag(-1);
    const down = waveFlag(1);
    expect(up).toHaveLength(FLAG.length);
    const col = (rows: string[], x: number) => rows.map((r) => r[x] ?? '.').join('');
    // The hoist side never moves, so the flag stays on the pole.
    expect(col(up, 7)).toBe(col(FLAG, 7));
    expect(col(up, 12)).toBe(col(FLAG, 12));
    expect(col(up, 14)).toBe(col(FLAG, 14).slice(1) + '.');
    expect(col(down, 14)).toBe('.' + col(FLAG, 14).slice(0, -1));
    expect(waveFlag(0)).toEqual(FLAG);
  });
});
