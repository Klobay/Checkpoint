import { describe, expect, it } from 'vitest';
import { clipInset, flip, screenTransition } from './expand';

const box = (left: number, top: number, width: number, height: number) => ({ left, top, width, height });
const SCREEN = box(232, 40, 1048, 780);
const CARD = box(472, 260, 180, 270);

describe('clipInset', () => {
  it('clips the screen down to the card, measured from each edge of the screen', () => {
    // top 260-40, right (232+1048)-(472+180), bottom (40+780)-(260+270), left 472-232
    expect(clipInset(CARD, SCREEN)).toBe('inset(220px 628px 290px 240px round 12px)');
  });
});

describe('flip', () => {
  it('moves and scales an element (origin top left) onto another box', () => {
    expect(flip(box(100, 100, 200, 300), box(300, 50, 100, 150))).toEqual({ x: -200, y: 50, scaleX: 2, scaleY: 2 });
  });
});

describe('screenTransition', () => {
  const origin = { key: 'celeste', card: CARD, screen: SCREEN };
  it('slides the new page up when going down the sidebar, down when going up', () => {
    expect(screenTransition('backup', 'settings', null, null, false)).toEqual({ kind: 'slide', dir: 1, clip: null });
    expect(screenTransition('settings', 'activity', null, null, false)).toEqual({ kind: 'slide', dir: -1, clip: null });
    expect(screenTransition('library', 'settings', null, null, false)).toEqual({ kind: 'slide', dir: -1, clip: null });
  });
  it('grows the game page out of the clicked card, and shrinks it back', () => {
    expect(screenTransition('game', 'library', 'celeste', origin, false)).toEqual({ kind: 'expand', dir: 0, clip: clipInset(CARD, SCREEN) });
    expect(screenTransition('library', 'game', 'celeste', origin, false)).toEqual({ kind: 'collapse', dir: 0, clip: clipInset(CARD, SCREEN) });
  });
  it('falls back to a fade when the game was opened from somewhere else, or motion is reduced', () => {
    expect(screenTransition('game', 'library', 'hades', origin, false).kind).toBe('fade');
    expect(screenTransition('game', 'library', 'celeste', origin, true).kind).toBe('fade');
    expect(screenTransition('library', 'game', 'celeste', null, false).kind).toBe('fade');
  });
});
