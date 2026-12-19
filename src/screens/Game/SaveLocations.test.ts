import { describe, expect, it } from 'vitest';
import { locationStatus } from './SaveLocations';

const root = { path: 'C:\\Saves', template: '<home>/Saves' };

describe('locationStatus', () => {
  it('says how many folders were found', () => {
    expect(locationStatus({ roots: [root] })).toBe('Found · 1 folder');
    expect(locationStatus({ roots: [root, { ...root, path: 'D:\\Saves' }] })).toBe('Found · 2 folders');
  });
  it('says when nothing is found yet', () => {
    expect(locationStatus({ roots: [] })).toBe('Not found yet');
  });
});
