import { useMemo, useState } from 'react';
import { motion } from 'motion/react';
import { FolderOpen, Search } from 'lucide-react';
import { CountUp } from '../../components/CountUp';
import { useApp } from '../../app/store';
import type { BackupEntry, GameView } from '../../api';
import { Button } from '../../components/Button';
import { Cover } from '../../components/Cover';
import { Segmented } from '../../components/Segmented';
import { formatBytes, plural } from '../../lib/format';
import { stagger } from '../../lib/motion';
import { useBackups } from '../../features/backups/useBackups';
import { BackupRow } from '../../features/backups/BackupRow';

type Kind = 'all' | 'pinned' | 'safety' | 'imported';

export function Vault() {
  const { lib, api, navigate, select } = useApp();
  const { list, error } = useBackups(null, true);
  const [query, setQuery] = useState('');
  const [kind, setKind] = useState<Kind>('all');

  const games = useMemo(() => new Map((lib?.games ?? []).map((g) => [g.key, g])), [lib]);
  const groups = useMemo(() => {
    const q = query.trim().toLowerCase();
    const m = new Map<string, BackupEntry[]>();
    for (const b of list ?? []) {
      if (q && !b.title.toLowerCase().includes(q) && !(b.label ?? '').toLowerCase().includes(q)) continue;
      if (kind === 'pinned' && !b.pinned) continue;
      if (kind === 'safety' && b.kind !== 'safety') continue;
      if (kind === 'imported' && b.kind !== 'imported') continue;
      m.set(b.gameKey, [...(m.get(b.gameKey) ?? []), b]);
    }
    return [...m.entries()].sort((a, b) => a[1][0].title.localeCompare(b[1][0].title));
  }, [list, query, kind]);

  const total = list?.length ?? 0;

  return (
    <div className="vault">
      <header className="page-head">
        <div>
          <h1>History</h1>
          <div className="page-sub">
            Every copy Checkpoint has kept on this PC: scheduled backups, backups you made, and safety copies taken before a restore.
          </div>
          <div className="page-sub">
            {list && (
              <>
                <strong>
                  <CountUp value={total} /> {total === 1 ? 'version' : 'versions'}
                </strong>
                {' · '}
              </>
            )}
            {lib && (
              <>
                <CountUp value={lib.vaultBytes} format={formatBytes} /> in <span className="mono">{lib.vaultDir}</span>
              </>
            )}
          </div>
        </div>
        <div className="page-actions">
          {lib && (
            <Button variant="ghost" icon={<FolderOpen size={16} />} onClick={() => api.openPath(lib.vaultDir)}>
              Open folder
            </Button>
          )}
          <Button onClick={() => navigate('settings')}>Change location</Button>
        </div>
      </header>

      <div className="library-toolbar">
        <Segmented
          id="vault-kind"
          label="Filter backups"
          value={kind}
          onChange={setKind}
          options={[
            { value: 'all', label: 'All', count: total },
            { value: 'pinned', label: 'Pinned', count: list?.filter((b) => b.pinned).length },
            { value: 'safety', label: 'Safety copies', count: list?.filter((b) => b.kind === 'safety').length },
            { value: 'imported', label: 'Imported', count: list?.filter((b) => b.kind === 'imported').length },
          ]}
        />
        <label className="search">
          <Search size={15} />
          <input className="search-input" placeholder="Search history" value={query} onChange={(e) => setQuery(e.target.value)} aria-label="Search history" />
        </label>
      </div>

      {error && <div className="callout callout-danger">{error}</div>}
      {list && groups.length === 0 && (
        <div className="empty">
          <div className="marker">EMPTY</div>
          <h3>{total ? 'No backups match' : 'Nothing in history yet'}</h3>
          <p>{total ? 'Try a different filter or search.' : 'Back up a game, or let the schedule do it, and its versions will appear here.'}</p>
          {!total && <Button onClick={() => navigate('library')}>Go to library</Button>}
        </div>
      )}

      {!list && !error && (
        <div className="vault-groups" aria-hidden="true">
          {Array.from({ length: 3 }, (_, i) => (
            <div key={i} className="vault-group skeleton-group">
              <div className="skeleton-line" style={{ width: 180, animationDelay: `${i * 80}ms` }} />
              <div className="skeleton-row" style={{ animationDelay: `${i * 80 + 40}ms` }} />
              <div className="skeleton-row" style={{ animationDelay: `${i * 80 + 80}ms` }} />
            </div>
          ))}
        </div>
      )}

      <div className="vault-groups">
        {groups.map(([key, entries], gi) => {
          const g: Pick<GameView, 'key' | 'title' | 'hasArt' | 'steamId'> = games.get(key) ?? { key, title: entries[0].title, hasArt: false, steamId: null };
          const size = entries.reduce((n, e) => n + e.size, 0);
          return (
            <motion.section className="vault-group" key={key} {...stagger(gi)}>
              <header className="vault-group-head">
                <button
                  className="vault-game"
                  onClick={() => {
                    select(key);
                    navigate('library');
                  }}
                  title="Show in library"
                >
                  <Cover game={g} className="vault-cover" />
                  <span className="vault-game-title">{g.title}</span>
                </button>
                <span className="faint">
                  {plural(entries.length, 'version')} · {formatBytes(size)}
                </span>
              </header>
              <div className="versions-list">
                {entries.map((b, i) => (
                  <BackupRow key={b.id} entry={b} latest={i === 0} />
                ))}
              </div>
            </motion.section>
          );
        })}
      </div>
    </div>
  );
}
