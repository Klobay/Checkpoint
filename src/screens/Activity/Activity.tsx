import { useEffect, useMemo, useState } from 'react';
import { BackToSettings } from '../Settings/BackToSettings';
import { motion } from 'motion/react';
import { AlertCircle, Archive, FileDown, RefreshCw, RotateCcw } from 'lucide-react';
import { useApp } from '../../app/store';
import type { ActivityEntry, ActivityKind } from '../../api';
import { Segmented } from '../../components/Segmented';
import { formatDateTime, formatRelative } from '../../lib/format';
import { stagger } from '../../lib/motion';
import { explainError } from '../../lib/errors';

const ICON: Record<ActivityKind, typeof Archive> = {
  scan: RefreshCw,
  backup: Archive,
  restore: RotateCcw,
  import: FileDown,
  error: AlertCircle,
};

type Filter = 'all' | 'backup' | 'restore' | 'error';

function dayLabel(iso: string) {
  const d = new Date(iso);
  const today = new Date();
  const y = new Date();
  y.setDate(today.getDate() - 1);
  if (d.toDateString() === today.toDateString()) return 'Today';
  if (d.toDateString() === y.toDateString()) return 'Yesterday';
  return d.toLocaleDateString(undefined, { weekday: 'long', month: 'short', day: 'numeric' });
}

export function Activity() {
  const { api, backupsVersion } = useApp();
  const [items, setItems] = useState<ActivityEntry[] | null>(null);
  const [filter, setFilter] = useState<Filter>('all');

  useEffect(() => {
    api.getActivity().then(setItems);
  }, [api, backupsVersion]);

  const shown = (items ?? []).filter((e) =>
    filter === 'all' ? true : filter === 'error' ? !e.ok : filter === 'restore' ? e.kind === 'restore' || e.kind === 'import' : e.kind === 'backup',
  );
  const days = useMemo(() => {
    const m = new Map<string, ActivityEntry[]>();
    for (const e of shown) m.set(dayLabel(e.at), [...(m.get(dayLabel(e.at)) ?? []), e]);
    return [...m.entries()];
  }, [shown]);
  const errors = (items ?? []).filter((e) => !e.ok).length;

  return (
    <div className="activity">
      <BackToSettings />
      <header className="page-head">
        <div>
          <h1>Activity</h1>
          <div className="page-sub">Scans, backups and restores, newest first.</div>
        </div>
      </header>
      <div className="library-toolbar">
        <Segmented
          id="activity-filter"
          label="Filter activity"
          value={filter}
          onChange={setFilter}
          options={[
            { value: 'all', label: 'All' },
            { value: 'backup', label: 'Backups' },
            { value: 'restore', label: 'Restores' },
            { value: 'error', label: 'Problems', count: errors || undefined },
          ]}
        />
      </div>
      {items && shown.length === 0 && (
        <div className="empty">
          <h3>Nothing here yet</h3>
          <p>{filter === 'error' ? 'No problems so far.' : 'Activity shows up as Checkpoint works.'}</p>
        </div>
      )}
      {days.map(([day, entries]) => (
        <section key={day} className="activity-day">
          <h3 className="section-label">{day}</h3>
          <div className="activity-list">
            {entries.map((e, i) => {
              const Icon = ICON[e.ok ? e.kind : 'error'];
              return (
                <motion.div key={e.id} className={`activity-row${e.ok ? '' : ' is-error'}`} {...stagger(i)}>
                  <span className="activity-icon">
                    <Icon size={15} />
                  </span>
                  <div className="activity-text">
                    <div>{e.title}</div>
                    <ActivityDetail text={e.detail} error={!e.ok} />
                  </div>
                  <span className="faint activity-time" title={formatDateTime(e.at)}>
                    {formatRelative(e.at)}
                  </span>
                </motion.div>
              );
            })}
          </div>
        </section>
      ))}
    </div>
  );
}

/** An error's explanation, with the technical part underneath for support. */
function ActivityDetail({ text, error }: { text: string; error: boolean }) {
  const { message, details } = error ? explainError(text) : { message: text, details: undefined };
  if (!details) return <div className="faint activity-detail selectable">{message}</div>;
  return (
    <>
      <div className="activity-detail selectable">{message}</div>
      <div className="faint mono activity-tech selectable">{details}</div>
    </>
  );
}
