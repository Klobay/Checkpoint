import { describe, expect, it } from 'vitest';
import type { GameView } from '../api';
import { canBackUp, initialSelection, selectionState, summarize, toggleShown } from './backupSelection';

const g = (title: string, store: GameView['store'], status: GameView['status'], size = 100) =>
  ({ key: title, title, store, status, size }) as GameView;
const GAMES = [
  g('Hades', 'epic', 'protected', 10),
  g('Celeste', 'steam', 'changed', 20),
  g('Elden Ring', 'steam', 'needsReview', 400),
  g('Signal Drift', 'manual', 'neverBackedUp', 5),
  g('Old Game', 'savesonly', 'restorable', 0),
  g('Empty', 'steam', 'noSaves', 0),
];
const keys = (s: Set<string>) => [...s].sort();

describe('canBackUp', () => {
  it('allows games with saves on disk that are not waiting for an answer', () => {
    expect(GAMES.filter(canBackUp).map((x) => x.title)).toEqual(['Hades', 'Celeste', 'Signal Drift']);
  });
});

describe('initialSelection', () => {
  it('ticks the games that need a backup', () => {
    expect(keys(initialSelection(GAMES))).toEqual(['Celeste', 'Signal Drift']);
  });
});

describe('toggleShown', () => {
  it('ticks every game shown that can be backed up, keeping other picks', () => {
    const steam = GAMES.filter((x) => x.store === 'steam');
    const out = toggleShown(new Set(['Hades']), steam);
    expect(keys(out)).toEqual(['Celeste', 'Hades']);
  });
  it('clears the shown games when all of them are already ticked', () => {
    const steam = GAMES.filter((x) => x.store === 'steam');
    expect(keys(toggleShown(new Set(['Hades', 'Celeste']), steam))).toEqual(['Hades']);
  });
});

describe('selectionState', () => {
  it('reports all, some or none of the shown games', () => {
    expect(selectionState(new Set(['Celeste']), GAMES.filter((x) => x.store === 'steam'))).toBe('all');
    expect(selectionState(new Set(['Hades']), GAMES)).toBe('some');
    expect(selectionState(new Set(), GAMES)).toBe('none');
    expect(selectionState(new Set(), [GAMES[2]])).toBe('none');
  });
});

describe('summarize', () => {
  it('counts only ticked games that are still in the library and can be backed up', () => {
    const s = summarize(GAMES, new Set(['Hades', 'Celeste', 'Elden Ring', 'Gone']));
    expect(s.keys).toEqual(['Hades', 'Celeste']);
    expect(s.bytes).toBe(30);
  });
});
