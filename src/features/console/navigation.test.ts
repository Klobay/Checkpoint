import { describe, expect, it } from 'vitest';
import type { GameView } from '../../api';
import { glyphFamily, keyAction, nextIndex, nextTab, padActions, repeatDue, tabGames } from './navigation';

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
    expect(nextTab('recent', -1)).toBe('all');
    expect(nextTab('all', 1)).toBe('recent');
    expect(nextTab('recent', 1)).toBe('installed');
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
});

describe('keyAction', () => {
  it('maps the keyboard', () => {
    expect(keyAction('ArrowLeft')).toBe('left');
    expect(keyAction('Enter')).toBe('a');
    expect(keyAction('Escape')).toBe('b');
    expect(keyAction('q')).toBe('lb');
    expect(keyAction('E')).toBe('rb');
    expect(keyAction('p')).toBe('x');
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
