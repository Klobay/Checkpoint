import { describe, expect, it } from 'vitest';
import { FLAG, LOGO_SIZE, POLE, rects, windFlag, windOffsets, WIND_FRAMES } from './logo';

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

describe('windFlag', () => {
  const col = (rows: string[], x: number) => rows.map((r) => r[x] ?? '.').join('');
  const frames = Array.from({ length: WIND_FRAMES }, (_, f) => windFlag(f));
  it('keeps the hoist side on the pole in every frame', () => {
    for (const f of frames) {
      for (const x of [7, 8]) expect(col(f, x)).toBe(col(FLAG, x));
      expect(f).toHaveLength(FLAG.length);
    }
  });
  it('never loses a pixel of the flag off the grid', () => {
    const count = (rows: string[]) => rows.join('').replaceAll('.', '').length;
    for (const f of frames) expect(count(f)).toBe(count(FLAG));
  });
  it('moves, with gusts that push the fly end further', () => {
    expect(new Set(frames.map((f) => f.join('|'))).size).toBeGreaterThan(4);
    const reach = (f: number) => Math.max(...windOffsets(f).map(Math.abs));
    expect(Math.max(...frames.map((_, f) => reach(f)))).toBe(2);
    expect(windFlag(WIND_FRAMES)).toEqual(frames[0]);
  });
});
