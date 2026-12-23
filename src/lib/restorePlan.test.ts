import { describe, expect, it } from 'vitest';
import type { RestorePlan } from '../api';
import { planCounts, planSummary } from './restorePlan';

const plan = (statuses: RestorePlan['items'][number]['status'][], more: Partial<RestorePlan> = {}) =>
  ({
    items: statuses.map((status) => ({ status })),
    roots: [{ target: 'C:\\Saves' }],
    extras: [],
    clearExtras: false,
    hasRegistry: false,
    ...more,
  }) as unknown as RestorePlan;
const extras = [{ rel: 'slot4.sav' }] as RestorePlan['extras'];

describe('planCounts', () => {
  it('counts what a restore writes', () => {
    expect(planCounts(plan(['new', 'diskNewer', 'diskOlder', 'different', 'identical']))).toEqual({
      new: 1,
      replace: 3,
      newer: 1,
      same: 1,
      remove: 0,
      nothing: false,
    });
  });

  it('counts files to remove only when they are to be removed', () => {
    expect(planCounts(plan(['identical'], { extras })).nothing).toBe(true);
    expect(planCounts(plan(['identical'], { extras, clearExtras: true }))).toMatchObject({ remove: 1, nothing: false });
  });

  it('has something to do for registry settings alone', () => {
    expect(planCounts(plan([], { hasRegistry: true })).nothing).toBe(false);
    expect(planCounts(plan(['identical'])).nothing).toBe(true);
  });
});

describe('planSummary', () => {
  it('says what a restore does in a sentence', () => {
    expect(planSummary(plan(['new', 'new', 'diskOlder', 'identical'], { extras, clearExtras: true })).change).toBe(
      '1 file is replaced, 2 are added and 1 is removed. What is there now is backed up first.',
    );
    expect(planSummary(plan(['diskOlder', 'different'])).change).toBe('2 files are replaced. What is there now is backed up first.');
    expect(planSummary(plan(['new'])).change).toBe('1 file is added.');
  });
  it('warns about newer progress', () => {
    expect(planSummary(plan(['diskNewer', 'new'])).warning).toBe('1 file on this PC is newer than this backup, so you go back to older progress.');
    expect(planSummary(plan(['diskNewer', 'diskNewer'])).warning).toBe('2 files on this PC are newer than this backup, so you go back to older progress.');
    expect(planSummary(plan(['new'])).warning).toBeNull();
  });
  it('says so when nothing would change, and when there is no folder to put the files in', () => {
    expect(planSummary(plan(['identical']))).toMatchObject({ possible: false, change: 'Your save folder already matches this backup.' });
    const lost = planSummary(plan(['new'], { roots: [{ target: null }] as RestorePlan['roots'] }));
    expect(lost.possible).toBe(false);
    expect(lost.change).toContain('no folder');
  });
  it('covers settings kept in the registry', () => {
    expect(planSummary(plan([], { hasRegistry: true }))).toMatchObject({ possible: true, change: "The game's settings in the Windows registry are put back." });
  });
});
