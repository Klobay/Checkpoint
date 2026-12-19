import { describe, expect, it } from 'vitest';
import { locationStatus, suggestionLine } from './SaveLocations';
import type { SaveSuggestion } from '../../api';

const root = { path: 'C:\\Saves', template: '<home>/Saves' };
const sugg: SaveSuggestion = {
  path: 'C:\\Users\\Ana\\AppData\\LocalLow\\Studio\\Game',
  reason: 'played',
  fileCount: 12,
  size: 3.4 * 1024 * 1024,
  lastModified: null,
};

describe('locationStatus', () => {
  it('says how many folders were found', () => {
    expect(locationStatus({ roots: [root], suggestions: [] })).toBe('Found · 1 folder');
    expect(locationStatus({ roots: [root, { ...root, path: 'D:\\Saves' }], suggestions: [] })).toBe('Found · 2 folders');
  });
  it('says when nothing is found yet', () => {
    expect(locationStatus({ roots: [], suggestions: [] })).toBe('Not found yet');
  });
  it('asks to check suggested folders', () => {
    expect(locationStatus({ roots: [], suggestions: [sugg] })).toBe('Maybe found · check');
  });
});

describe('suggestionLine', () => {
  it('gives files, size and when it changed', () => {
    const now = new Date('2026-12-19T12:00:00Z');
    const line = suggestionLine({ ...sugg, lastModified: '2026-12-19T10:00:00Z' }, now.getTime());
    expect(line).toBe('12 files · 3.4 MB · changed 2 h ago');
  });
  it('leaves out an unknown date', () => {
    expect(suggestionLine({ ...sugg, fileCount: 1 })).toBe('1 file · 3.4 MB');
  });
});
