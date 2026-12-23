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

const files = (n: number) => `${n} ${n === 1 ? 'file' : 'files'}`;
const is = (n: number) => (n === 1 ? 'is' : 'are');

/** What restoring `plan` does, in words, for where a table of files doesn't fit. */
export function planSummary(plan: RestorePlan): { possible: boolean; change: string; warning: string | null } {
  const c = planCounts(plan);
  if (plan.roots.some((r) => !r.target)) {
    return { possible: false, change: 'This PC has no folder for these saves yet. Restore this backup from the desktop, where you can pick one.', warning: null };
  }
  if (c.nothing) return { possible: false, change: 'Your save folder already matches this backup.', warning: null };
  const parts = (
    [
      [c.replace, 'replaced'],
      [c.new, 'added'],
      [c.remove, 'removed'],
    ] as const
  )
    .filter(([n]) => n > 0)
    .map(([n, what], i) => `${i === 0 ? files(n) : n} ${is(n)} ${what}`);
  const list = parts.length > 1 ? `${parts.slice(0, -1).join(', ')} and ${parts.at(-1)}` : parts[0];
  const change = !list
    ? "The game's settings in the Windows registry are put back."
    : `${list}.${c.replace + c.remove > 0 ? ' What is there now is backed up first.' : ''}`;
  const warning = c.newer ? `${files(c.newer)} on this PC ${is(c.newer)} newer than this backup, so you go back to older progress.` : null;
  return { possible: true, change, warning };
}
