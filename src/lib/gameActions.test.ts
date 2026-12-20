import { describe, expect, it } from 'vitest';
import { gameActions } from './gameActions';

type G = Parameters<typeof gameActions>[0];
const g = (status: G['status'], launch: G['launch'] = 'url', running = false): G => ({ status, launch, running });

describe('gameActions', () => {
  it('keeps backing up, restoring and adding folders in the menu when the game can be played', () => {
    expect(gameActions(g('protected'))).toEqual({ main: null, menu: ['backup', 'restore', 'addFolder'] });
  });

  it('shows Back up now when there is no Play button, so the page still has an action', () => {
    expect(gameActions(g('changed', null))).toEqual({ main: 'backup', menu: ['backup', 'restore', 'addFolder'] });
  });

  it('shows the only way forward for games with no saves on this PC', () => {
    expect(gameActions(g('restorable')).main).toBe('restoreLatest');
    expect(gameActions(g('restorable')).menu).toEqual(['addFolder']);
    expect(gameActions(g('noSaves')).main).toBe('addSaveFolder');
    expect(gameActions(g('noSaves')).menu).toEqual(['restore']);
  });

  it('never offers a backup while the saves need sorting out', () => {
    expect(gameActions(g('needsReview'))).toEqual({ main: null, menu: ['restore', 'addFolder'] });
  });

  it('offers to change the program only for games started from one, and not while running', () => {
    expect(gameActions(g('protected', 'program')).menu).toContain('changeProgram');
    expect(gameActions(g('protected', 'program', true)).menu).not.toContain('changeProgram');
  });
});
