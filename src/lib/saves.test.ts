import { describe, expect, it } from 'vitest';
import { backupToRestore, saveMeta, switchMessage } from './saves';
import type { BackupEntry, SaveView } from '../api';

const NOW = new Date('2026-12-18T12:00:00Z').getTime();
const ago = (ms: number) => new Date(NOW - ms).toISOString();

const save = (over: Partial<SaveView> = {}): SaveView => ({
  id: 'mid',
  name: 'Mid-game',
  created: ago(1e9),
  active: false,
  updated: ago(2 * 3600_000),
  size: 1_258_291,
  versions: 3,
  latestId: 'b1',
  ...over,
});

describe('saveMeta', () => {
  it('summarises when, how many backups and size', () => {
    expect(saveMeta(save(), NOW)).toBe('Updated 2 h ago · 3 backups · 1.2 MB');
    expect(saveMeta(save({ versions: 1 }), NOW)).toBe('Updated 2 h ago · 1 backup · 1.2 MB');
  });
  it('says when a save has no files yet', () => {
    expect(saveMeta(save({ updated: null, versions: 0, size: 0 }), NOW)).toBe('No files yet');
  });
});

describe('switchMessage', () => {
  it('explains what happens to both saves', () => {
    const m = switchMessage({ title: 'Hades', store: 'epic', steamCloud: false, ownCloud: false }, 'Main save', 'Mid-game');
    expect(m).toContain('Your progress in Main save is kept');
    expect(m).toContain('Mid-game');
    expect(m).toContain('Close Hades');
    expect(m).not.toContain('Steam');
  });
  it('mentions Steam Cloud for games it syncs', () => {
    const m = switchMessage({ title: 'Elden Ring', store: 'steam', steamCloud: true, ownCloud: false }, 'Endgame', 'Mid-game');
    expect(m).toContain('If Steam asks which files to keep, choose the ones on this PC.');
    expect(m).toContain('If you also play on another PC or Steam Deck, let it sync first.');
  });
  it('leaves Steam Cloud out for Steam games it does not sync', () => {
    const m = switchMessage({ title: 'Tiny Courier', store: 'steam', steamCloud: false, ownCloud: false }, 'Main save', 'Mid-game');
    expect(m).not.toContain('Steam');
  });
  it('warns about a game that keeps saves in its own cloud', () => {
    const m = switchMessage({ title: 'Forza Horizon 5', store: 'steam', steamCloud: true, ownCloud: true }, 'Main save', 'Second account');
    expect(m).toContain("Forza Horizon 5 also keeps saves in its own cloud, which can put back the save you're leaving.");
    expect(m).toContain('Turn off cloud saves in the game first');
  });
});

describe('backupToRestore', () => {
  const b = (id: string, slot: string) => ({ id, slot }) as BackupEntry;
  const saves = [
    { id: 'main', active: false },
    { id: 'mid', active: true },
  ] as SaveView[];
  it('is the newest backup of the save being played, not of the one just switched away from', () => {
    expect(backupToRestore([b('3', 'main'), b('2', 'mid'), b('1', 'mid')], saves, true)?.id).toBe('2');
  });
  it('is never a backup of another save while the game has files', () => {
    expect(backupToRestore([b('3', 'main')], saves, true)).toBeUndefined();
  });
  it('is the newest of all when the game has no files yet', () => {
    expect(backupToRestore([b('3', 'main')], saves, false)?.id).toBe('3');
    expect(backupToRestore([b('3', 'main'), b('2', 'mid')], saves, false)?.id).toBe('2');
  });
  it('waits until both lists are there', () => {
    expect(backupToRestore(null, saves, false)).toBeUndefined();
    expect(backupToRestore([b('3', 'main')], null, false)).toBeUndefined();
  });
});
