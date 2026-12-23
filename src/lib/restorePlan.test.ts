import { describe, expect, it } from 'vitest';
import type { RestorePlan } from '../api';
import { planCounts } from './restorePlan';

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
