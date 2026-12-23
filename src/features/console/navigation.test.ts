import { describe, expect, it } from 'vitest';
import type { GameView } from '../../api';
import {
  comboActions,
  glyphFamily,
  gridGames,
  gridMove,
  keyAction,
  letterJump,
  letterOf,
  nextIndex,
  nextTab,
  overlayCombo,
  padActions,
  repeatDue,
  rowGames,
  searchGames,
  tabGames,
  type Action,
} from './navigation';

const g = (title: string, o: Partial<GameView> = {}) => ({ key: title, title, installed: true, lastPlayed: null, lastModified: null, ...o }) as GameView;
const buttons = (...on: number[]) => Array.from({ length: 17 }, (_, i) => on.includes(i));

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
    expect(
      tabGames(
        games.map((x, i) => ({ ...x, favorite: i === 0 })),
        'favorites',
      ),
    ).toHaveLength(1);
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
    expect([...padActions(buttons(8, 9), [0, 0], 'lb+rb')].sort()).toEqual(['menu', 'view']);
    expect(overlayCombo(buttons(8, 9), 'off')).toBe(false);
    expect([...comboActions('view+menu')].sort()).toEqual(['menu', 'view']);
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
  it('speeds up when it stays held, to cross a long list', () => {
    expect(repeatDue(0, 1000, 1065)).toBe(false);
    expect(repeatDue(0, 2000, 2065)).toBe(true);
  });
});

describe('triggers, View and the right stick', () => {
  it('have actions of their own', () => {
    expect([...padActions(buttons(6), [0, 0])]).toEqual(['lt']);
    expect([...padActions(buttons(7), [0, 0])]).toEqual(['rt']);
    expect([...padActions(buttons(8), [0, 0])]).toEqual(['view']);
    expect([...padActions(buttons(), [0, 0, 0, 0.9])]).toEqual(['pagedown']);
    expect([...padActions(buttons(), [0, 0, 0, -0.9])]).toEqual(['pageup']);
    expect([...padActions(buttons(), [0, 0, 0.9, 0.2])]).toEqual([]);
  });
});

describe('a stick that is held', () => {
  const held = (...a: Action[]) => new Set<Action>(a);
  it('has to come back further than it was pushed, so it never flickers at the edge', () => {
    expect([...padActions(buttons(), [0.45, 0])]).toEqual([]);
    expect([...padActions(buttons(), [0.45, 0], 'off', held('right'))]).toEqual(['right']);
    expect([...padActions(buttons(), [0.3, 0], 'off', held('right'))]).toEqual([]);
  });
  it('keeps its direction near a diagonal', () => {
    expect([...padActions(buttons(), [0.6, 0.65], 'off', held('right'))]).toEqual(['right']);
    expect([...padActions(buttons(), [0.6, 0.65])]).toEqual(['down']);
    expect([...padActions(buttons(), [0.3, 0.9], 'off', held('right'))]).toEqual(['down']);
  });
});

describe('letterJump', () => {
  const games = ['7 Days', 'Abzu', 'Apex', 'Braid', 'celeste', 'Control', 'Zelda'].map((t) => g(t));
  it('knows a title by its first letter, and everything else as #', () => {
    expect(letterOf('celeste')).toBe('C');
    expect(letterOf('Élan')).toBe('E');
    expect(letterOf('7 Days')).toBe('#');
    expect(letterOf('')).toBe('#');
  });
  it('goes to the first game of the next letter, and stays on the last one', () => {
    expect(letterJump(games, 0, 1)).toBe(1);
    expect(letterJump(games, 1, 1)).toBe(3);
    expect(letterJump(games, 4, 1)).toBe(6);
    expect(letterJump(games, 6, 1)).toBe(6);
  });
  it('goes back to the start of this letter first, then to the one before', () => {
    expect(letterJump(games, 5, -1)).toBe(4);
    expect(letterJump(games, 4, -1)).toBe(3);
    expect(letterJump(games, 0, -1)).toBe(0);
    expect(letterJump([], 0, 1)).toBe(0);
  });
});

describe('searchGames', () => {
  const games = ['The Witcher 3', 'Witch It', "Baldur's Gate 3", 'Forza Horizon 5'].map((t) => g(t));
  const titles = (q: string) => searchGames(games, q).map((x) => x.title);
  it('finds words by how they start, the start of the name first', () => {
    expect(titles('wit')).toEqual(['Witch It', 'The Witcher 3']);
    expect(titles('forza 5')).toEqual(['Forza Horizon 5']);
  });
  it('ignores case, accents and punctuation', () => {
    expect(titles('BALDURS')).toEqual(["Baldur's Gate 3"]);
    expect(titles('bàldur')).toEqual(["Baldur's Gate 3"]);
  });
  it('shows nothing before something is typed', () => {
    expect(titles('  ')).toEqual([]);
    expect(titles('xyz')).toEqual([]);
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
