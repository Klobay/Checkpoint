import type { FileStatus, RestorePlan } from '../../api';
import { formatBytes, formatDateTime } from '../../lib/format';

const STATUS: Record<FileStatus, { label: string; tone: string; order: number }> = {
  diskNewer: { label: 'Replaces newer file', tone: 'tag-warning', order: 0 },
  different: { label: 'Replaces file', tone: 'tag-warning', order: 1 },
  diskOlder: { label: 'Replaces older file', tone: 'tag', order: 2 },
  new: { label: 'New', tone: 'tag-success', order: 3 },
  identical: { label: 'Identical', tone: 'tag', order: 4 },
};

export function PlanTable({ plan }: { plan: RestorePlan }) {
  const items = [...plan.items].sort((a, b) => STATUS[a.status].order - STATUS[b.status].order || a.targetRel.localeCompare(b.targetRel));
  const multiRoot = plan.roots.length > 1;
  return (
    <div className="plan-table" role="table" aria-label="Files to restore">
      <div className="plan-row plan-headrow" role="row">
        <span role="columnheader">File</span>
        <span role="columnheader">Change</span>
        <span role="columnheader">In backup</span>
        <span role="columnheader">On this PC</span>
      </div>
      <div className="plan-body">
        {items.map((i) => (
          <div className={`plan-row${i.status === 'identical' ? ' is-quiet' : ''}`} role="row" key={`${i.root}/${i.rel}`}>
            <span role="cell" className="mono truncate selectable" title={`${plan.roots[i.root].target ?? ''}\\${i.targetRel}`}>
              {multiRoot && <span className="faint">{i.root + 1} · </span>}
              {i.targetRel}
            </span>
            <span role="cell">
              <span className={`tag ${STATUS[i.status].tone}`}>{STATUS[i.status].label}</span>
            </span>
            <span role="cell" className="plan-when">
              <span>{formatDateTime(i.archiveModified)}</span>
              <span className="faint tabular">{formatBytes(i.archiveSize)}</span>
            </span>
            <span role="cell" className="plan-when">
              {i.diskModified ? (
                <>
                  <span className={i.status === 'diskNewer' ? 'tone-warning' : ''}>{formatDateTime(i.diskModified)}</span>
                  <span className="faint tabular">{i.diskSize !== null ? formatBytes(i.diskSize) : ''}</span>
                </>
              ) : (
                <span className="faint">—</span>
              )}
            </span>
          </div>
        ))}
      </div>
    </div>
  );
}
