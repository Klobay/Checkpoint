/**
 * The Checkpoint mark: a pixel flag on a pole, drawn on a 23×23 grid. One character per
 * pixel ("." is empty). The SVG files in `src/assets` and the app icons are made from
 * these rows; the opening animation draws them directly.
 */
export const LOGO_SIZE = 23;

export const PALETTE: Record<string, string> = {
  W: '#F5F0EB', // pole
  w: '#DDD5D0', // pole top
  g: '#B9ACA8', // pole shade
  G: '#8E8480', // pole top shade
  d: '#555555', // base
  k: '#333333', // base shade
  O: '#FF8A00', // flag
  o: '#FFA01E', // flag light
  R: '#EE5A05', // flag shade
  r: '#B8370A', // flag deep shade
};

const pad = (rows: string[]) => rows.map((r) => r.padEnd(LOGO_SIZE, '.'));

/** Pole, its top and the base. */
export const POLE = pad(['....WWW', '...Gwwg', '....GG', ...Array<string>(18).fill('....Wg'), '..dddddk', '.dkkkkkkk']);

/** The flag, with its notched fly end. */
export const FLAG = pad([
  '',
  '',
  '........OoooO',
  '.......ORRRROooo',
  '.......RRROOORRROOooOR',
  '.......RROOOOOOORRRORR',
  '.......OOOOOOOOOOOOOr',
  '.......OOOOOOOOOOOOR',
  '.......OOOOOOOOOOOOR',
  '.......OOOOOOOOOOOOR',
  '.......OOOOOOOOOOOORR',
  '.......ORRRROOOORROORr',
  '.......RRrrrRRRRRRROOR',
  '.......rr...rrrrRRRrrr',
  '...............rrrr',
  ...Array<string>(8).fill(''),
]);

export type PixelRect = { x: number; y: number; w: number; h: number; fill: string };

/** The pixels of `rows` as rects, each row's runs of one colour merged. */
export function rects(rows: string[], palette: Record<string, string> = PALETTE): PixelRect[] {
  const out: PixelRect[] = [];
  rows.forEach((row, y) => {
    for (let x = 0; x < row.length; ) {
      const c = row[x];
      let end = x + 1;
      while (row[end] === c) end++;
      if (palette[c]) out.push({ x, y, w: end - x, h: 1, fill: palette[c] });
      x = end;
    }
  });
  return out;
}


/** Frames of the flag in the wind, shown at 5 a second; the hoist side stays on the pole. */
export const WIND_FRAMES = 12;
export const WIND_FPS = 5;

/** How far each column of the flag is pushed up (−) or down (+) in wind frame `f`. */
export function windOffsets(f: number): number[] {
  const step = ((f % WIND_FRAMES) + WIND_FRAMES) % WIND_FRAMES;
  const gust = step >= 6 && step <= 9 ? 2 : 1.25;
  const phase = (2 * Math.PI * step * 2) / WIND_FRAMES;
  return Array.from({ length: LOGO_SIZE }, (_, x) => {
    const reach = Math.max(0, Math.min(1, (x - 8) / 13));
    return Math.round(reach * gust * Math.sin(phase - (x - 8) * 0.7)) || 0;
  });
}

export function windFlag(f: number): string[] {
  const dy = windOffsets(f);
  return FLAG.map((row, y) => [...row].map((_, x) => FLAG[y - dy[x]]?.[x] ?? '.').join(''));
}
