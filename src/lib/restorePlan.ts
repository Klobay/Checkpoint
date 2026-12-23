import type { RestorePlan } from '../api';

/** What restoring `plan` does to the files on this PC. */
export function planCounts(plan: RestorePlan) {
  const c = { new: 0, replace: 0, newer: 0, same: 0, remove: plan.clearExtras ? plan.extras.length : 0 };
  for (const i of plan.items) {
    if (i.status === 'new') c.new++;
    else if (i.status === 'identical') c.same++;
    else {
      c.replace++;
      if (i.status === 'diskNewer') c.newer++;
    }
  }
  return { ...c, nothing: c.new + c.replace + c.remove === 0 && !plan.hasRegistry };
}
