import { describe, expect, it } from 'vitest';
import { capital, formatBytes, formatRelative, statusLine, statusTone, monogram, storeName } from './format';

const NOW = new Date('2026-12-18T12:00:00Z').getTime();
const ago = (ms: number) => new Date(NOW - ms).toISOString();

describe('formatRelative', () => {
  it('uses short human phrases', () => {
    expect(formatRelative(ago(20_000), NOW)).toBe('just now');
    expect(capital(formatRelative(ago(20_000), NOW))).toBe('Just now');
    expect(formatRelative(ago(5 * 60_000), NOW)).toBe('5 min ago');
    expect(formatRelative(ago(2 * 3600_000), NOW)).toBe('2 h ago');
    expect(formatRelative(ago(26 * 3600_000), NOW)).toBe('yesterday');
    expect(formatRelative(ago(5 * 86400_000), NOW)).toBe('5 days ago');
    expect(formatRelative(null, NOW)).toBe('never');
  });
});

describe('formatBytes', () => {
  it('scales units', () => {
    expect(formatBytes(512)).toBe('512 B');
    expect(formatBytes(1536)).toBe('1.5 KB');
    expect(formatBytes(312_000_000)).toBe('297.5 MB');
    expect(formatBytes(0)).toBe('0 B');
  });
});

describe('statusLine', () => {
  it('describes protection in one phrase', () => {
    expect(statusLine({ status: 'protected', lastBackup: ago(2 * 3600_000) }, NOW)).toBe('Backed up 2 h ago');
    expect(statusLine({ status: 'changed', lastBackup: ago(3600_000) }, NOW)).toBe('Changed since backup');
    expect(statusLine({ status: 'neverBackedUp', lastBackup: null }, NOW)).toBe('Never backed up');
    expect(statusLine({ status: 'restorable', lastBackup: ago(3600_000) }, NOW)).toBe('Backup ready to restore');
    expect(statusLine({ status: 'noSaves', lastBackup: null }, NOW)).toBe('No saves found');
    expect(statusLine({ status: 'needsReview', lastBackup: null }, NOW)).toBe('Which save is this?');
  });
  it('marks a save folder that needs a look as a warning', () => {
    expect(statusTone('needsReview')).toBe('warning');
  });
});

describe('monogram and store names', () => {
  it('builds two-letter monograms', () => {
    expect(monogram('Hollow Knight')).toBe('HK');
    expect(monogram('celeste')).toBe('CE');
    expect(monogram('The Elder Scrolls V: Skyrim')).toBe('ES');
    expect(monogram('8')).toBe('8');
  });
  it('names stores', () => {
    expect(storeName('savesonly')).toBe('Not installed');
    expect(storeName('battlenet')).toBe('Battle.net');
  });
});
