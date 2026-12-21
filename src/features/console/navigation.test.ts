import { describe, expect, it } from 'vitest';
import type { GameView } from '../../api';
import { glyphFamily, gridGames, gridMove, keyAction, nextIndex, nextTab, overlayCombo, comboActions, padActions, repeatDue, rowGames, tabGames } from './navigation';

const g = (title: string, o: Partial<GameView> = {}) => ({ key: title, title, installed: true, lastPlayed: null, lastModified: null, ...o }) as GameView;

describe('glyphFamily', () => {
  it('knows PlayStation controllers by name or vendor', () => {
    expect(glyphFamily('DualSense Wireless Controller (STANDARD GAMEPAD Vendor: 054c Product: 0ce6)')).toBe('playstation');
    expect(glyphFamily('Wireless Controller (STANDARD GAMEPAD Vendor: 054c Product: 09cc)')).toBe('playstation');
  });
  it('shows Xbox buttons for every other controller', () => {
    expect(glyphFamily('Xbox 360 Controller (XInput STANDARD GAMEPAD)')).toBe('xbox');
    expect(glyphFamily('8BitDo Pro 2')).toBe('xbox');
  });
});

describe('tabGames', () => {
  const games = [
    g('Alpha', { lastModified: '2026-12-01T10:00:00Z' }),
    g('Beta', { lastPlayed: '2026-12-19T10:00:00Z', lastModified: '2026-12-02T10:00:00Z' }),
    g('Gamma', { installed: false }),
    g('Delta', { lastPlayed: '2026-12-10T10:00:00Z' }),
  ];
  it('lists recent games newest first, by last play or save change', () => {
    expect(tabGames(games, 'recent').map((x) => x.title)).toEqual(['Beta', 'Delta', 'Alpha']);
  });
  it('lists installed games, and all games', () => {
    expect(tabGames(games, 'installed').map((x) => x.title)).toEqual(['Alpha', 'Beta', 'Delta']);
    expect(tabGames(games, 'all')).toHaveLength(4);
    expect(tabGames(games.map((x, i) => ({ ...x, favorite: i === 0 })), 'favorites')).toHaveLength(1);
    expect(tabGames(games, 'stats')).toEqual([]);
  });
});

describe('moving', () => {
  it('stops at the ends of a row', () => {
    expect(nextIndex(0, -1, 5)).toBe(0);
    expect(nextIndex(4, 1, 5)).toBe(4);
    expect(nextIndex(2, 1, 5)).toBe(3);
    expect(nextIndex(3, 1, 0)).toBe(0);
  });
  it('wraps around the tabs', () => {
    expect(nextTab('recent', -1)).toBe('stats');
    expect(nextTab('stats', 1)).toBe('recent');
    expect(nextTab('recent', 1)).toBe('favorites');
  });
});

describe('padActions', () => {
  const buttons = (...on: number[]) => Array.from({ length: 17 }, (_, i) => on.includes(i));
  it('reads the standard layout', () => {
    expect([...padActions(buttons(0, 5, 9), [0, 0])].sort()).toEqual(['a', 'menu', 'rb']);
    expect([...padActions(buttons(14), [0, 0])]).toEqual(['left']);
  });
  it('reads the left stick past its dead zone', () => {
    expect([...padActions(buttons(), [0.8, -0.1])]).toEqual(['right']);
    expect([...padActions(buttons(), [0.3, 0.9])]).toEqual(['down']);
    expect([...padActions(buttons(), [0.2, -0.2])]).toEqual([]);
  });
  it('leaves View + Menu held together to the overlay', () => {
    expect([...padActions(buttons(8, 9), [0, 0])]).toEqual([]);
    expect(overlayCombo(buttons(8, 9))).toBe(true);
    expect(overlayCombo(buttons(9))).toBe(false);
    expect(overlayCombo(buttons(4, 5), 'lb+rb')).toBe(true);
    expect([...padActions(buttons(4, 5), [0, 0], 'lb+rb')]).toEqual([]);
    expect([...padActions(buttons(8, 9), [0, 0], 'lb+rb')].sort()).toEqual(['menu']);
    expect(overlayCombo(buttons(8, 9), 'off')).toBe(false);
    expect([...comboActions('view+menu')]).toEqual(['menu']);
    expect([...comboActions('lb+rb')].sort()).toEqual(['lb', 'rb']);
    expect(comboActions('off').size).toBe(0);
  });
});

describe('keyAction', () => {
  it('maps the keyboard', () => {
    expect(keyAction('ArrowLeft')).toBe('left');
    expect(keyAction('Enter')).toBe('a');
    expect(keyAction('Escape')).toBe('b');
    expect(keyAction('q')).toBe('lb');
    expect(keyAction('E')).toBe('rb');
    expect(keyAction('p')).toBe('x');
    expect(keyAction('s')).toBe('y');
    expect(keyAction('z')).toBe(null);
  });
});

describe('repeatDue', () => {
  it('repeats a held direction after a pause, then quickly', () => {
    expect(repeatDue(0, 0, 100)).toBe(false);
    expect(repeatDue(0, 0, 400)).toBe(true);
    expect(repeatDue(0, 400, 450)).toBe(false);
    expect(repeatDue(0, 400, 520)).toBe(true);
  });
});

describe('rowGames and gridGames', () => {
  const games = Array.from({ length: 14 }, (_, i) =>
    g(`Game ${String.fromCharCode(90 - i)}`, { lastPlayed: i < 12 ? `2026-12-${String(i + 1).padStart(2, '0')}T10:00:00Z` : null }),
  );
  it('puts the 10 most recently used games in the row, newest first', () => {
    const row = rowGames(games);
    expect(row).toHaveLength(10);
    expect(row[0].title).toBe('Game O'); // played Dec 12
    expect(row[9].title).toBe('Game X'); // played Dec 3
  });
  it('fills the row with the rest when few games were used', () => {
    expect(rowGames([g('B'), g('A', { lastPlayed: '2026-12-01T10:00:00Z' })]).map((x) => x.title)).toEqual(['A', 'B']);
  });
  it('lists every game in the grid, A to Z, ignoring case', () => {
    expect(gridGames([g('beta'), g('Alpha'), g('Gamma')]).map((x) => x.title)).toEqual(['Alpha', 'beta', 'Gamma']);
  });
});

describe('gridMove', () => {
  // 3 columns, 8 games: rows [0 1 2] [3 4 5] [6 7]
  it('moves within the grid and stays put at the sides', () => {
    expect(gridMove(4, 'left', 3, 8)).toBe(3);
    expect(gridMove(3, 'left', 3, 8)).toBe(3);
    expect(gridMove(5, 'right', 3, 8)).toBe(5);
    expect(gridMove(7, 'right', 3, 8)).toBe(7);
    expect(gridMove(1, 'down', 3, 8)).toBe(4);
    expect(gridMove(4, 'up', 3, 8)).toBe(1);
  });
  it('leaves the grid going up from its first row', () => {
    expect(gridMove(2, 'up', 3, 8)).toBe('out');
  });
  it('goes down to the last game when the row below is shorter, and stays on the last row', () => {
    expect(gridMove(5, 'down', 3, 8)).toBe(7);
    expect(gridMove(6, 'down', 3, 8)).toBe(6);
  });
  it('copes with an empty grid', () => {
    expect(gridMove(0, 'down', 3, 0)).toBe(0);
    expect(gridMove(0, 'up', 3, 0)).toBe('out');
  });
});
