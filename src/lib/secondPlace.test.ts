import { describe, expect, it } from 'vitest';
import type { SecondPlaceStatus } from '../api';
import { secondPlaceText } from './secondPlace';

const now = Date.parse('2026-12-22T12:00:00Z');
const status = (s: Partial<SecondPlaceStatus>): SecondPlaceStatus => ({
  dir: 'E:\\Checkpoint backups',
  available: true,
  copying: false,
  waiting: 0,
  lastCopied: '2026-12-22T11:58:00Z',
  error: null,
  sameDrive: false,
  ...s,
});

describe('secondPlaceText', () => {
  it('says how the copy is doing', () => {
    expect(secondPlaceText(status({}), now)).toBe('Up to date · copied 2 min ago');
    expect(secondPlaceText(status({ copying: true, waiting: 12 }), now)).toBe('Copying… 12 left');
    expect(secondPlaceText(status({ available: false, lastCopied: '2026-12-21T10:00:00Z' }), now)).toBe('Not connected · last copied yesterday');
    expect(secondPlaceText(status({ available: false, lastCopied: null }), now)).toBe('Not connected · nothing copied yet');
    expect(secondPlaceText(status({ lastCopied: null }), now)).toBe('Nothing copied yet');
    expect(secondPlaceText(status({ error: 'The drive is full. Details: os error 112' }), now)).toBe('The drive is full.');
  });
});
