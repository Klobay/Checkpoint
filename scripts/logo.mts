// Writes src/assets/logo-mark.svg and logo.svg from the pixel rows in src/lib/logo.ts.
// Run: npx tsx scripts/logo.mts
import { writeFileSync } from 'node:fs';
import { FLAG, LOGO_SIZE, POLE, rects } from '../src/lib/logo.ts';
const body = (rows: string[]) =>
  rects(rows)
    .map((r) => `<rect x="${r.x}" y="${r.y}" width="${r.w}" height="${r.h}" fill="${r.fill}"/>`)
    .join('');
const out = new URL('../src/assets', import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, '$1');
const mark = `<svg xmlns="http://www.w3.org/2000/svg" width="${LOGO_SIZE * 8}" height="${LOGO_SIZE * 8}" viewBox="0 0 ${LOGO_SIZE} ${LOGO_SIZE}" shape-rendering="crispEdges">
  <!-- Generated from src/lib/logo.ts. The app mark without its tile, for places that already sit on black. -->
  <g>${body(POLE)}</g>
  <g>${body(FLAG)}</g>
</svg>
`;
// The tile fills the icon like other Windows apps, the mark 37 px per pixel in the middle.
const S = 37,
  O = (1024 - LOGO_SIZE * S) / 2;
const tile = `<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" viewBox="0 0 1024 1024">
  <!-- Generated from src/lib/logo.ts. -->
  <rect x="16" y="16" width="992" height="992" rx="224" fill="#0D0D0D"/>
  <rect x="20" y="20" width="984" height="984" rx="220" fill="none" stroke="#292929" stroke-width="8"/>
  <g transform="translate(${O} ${O}) scale(${S})" shape-rendering="crispEdges">${body(POLE)}${body(FLAG)}</g>
</svg>
`;
writeFileSync(out + '/logo-mark.svg', mark);
writeFileSync(out + '/logo.svg', tile);
