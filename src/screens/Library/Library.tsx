import { useEffect, useMemo, useRef, useState } from 'react';
import { FileDown, Plus, RefreshCw, Save, Search, X } from 'lucide-react';
import { useApp } from '../../app/store';
import type { GameView, Store } from '../../api';
import { Button } from '../../components/Button';
import { Segmented, type SegmentOption } from '../../components/Segmented';
import { plural } from '../../lib/format';
import { Carousel } from './Carousel';
import { GameDetail } from './GameDetail';
import { errorText } from '../../lib/errors';

type Filter = 'all' | 'attention' | 'restorable' | Store;

const STORE_FILTERS: { value: Store; label: string }[] = [
  { value: 'steam', label: 'Steam' },
  { value: 'epic', label: 'Epic' },
  { value: 'gog', label: 'GOG' },
  { value: 'xbox', label: 'Xbox' },
  { value: 'ea', label: 'EA' },
  { value: 'ubisoft', label: 'Ubisoft' },
  { value: 'battlenet', label: 'Battle.net' },
  { value: 'manual', label: 'Added' },
];

const needsBackup = (g: GameView) => g.status === 'changed' || g.status === 'neverBackedUp';

export function Library() {
  const { lib, selectedKey, select, backup, scan, scanning, openAddGame, navigate, api, toast, refresh } = useApp();
  const [filter, setFilter] = useState<Filter>('all');
  const [query, setQuery] = useState('');
  const [bulk, setBulk] = useState(false);
  const search = useRef<HTMLInputElement>(null);

  const games = lib?.games ?? [];
  const attention = games.filter(needsBackup);
  const protectedCount = games.filter((g) => g.status === 'protected').length;
  const restorable = games.filter((g) => g.status === 'restorable').length;
  const reviewCount = games.filter((g) => g.status === 'needsReview').length;

  const options = useMemo(() => {
    const o: SegmentOption<Filter>[] = [{ value: 'all', label: 'All', count: games.length }];
    if (attention.length) o.push({ value: 'attention', label: 'Needs backup', count: attention.length });
    if (restorable) o.push({ value: 'restorable', label: 'To restore', count: restorable });
    for (const s of STORE_FILTERS) {
      const n = games.filter((g) => g.store === s.value).length;
      if (n) o.push({ value: s.value, label: s.label, count: n });
    }
    return o;
  }, [games, attention.length, restorable]);

  const visible = useMemo(() => {
    const q = query.trim().toLowerCase();
    return games.filter((g) => {
      if (q && !g.title.toLowerCase().includes(q)) return false;
      if (filter === 'all') return true;
      if (filter === 'attention') return needsBackup(g);
      if (filter === 'restorable') return g.status === 'restorable';
      return g.store === filter;
    });
  }, [games, filter, query]);

  // Keep a valid selection.
  useEffect(() => {
    if (!visible.length) return;
    if (!visible.some((g) => g.key === selectedKey)) select(visible[0].key);
  }, [visible, selectedKey, select]);

  // "/" or Ctrl+K focuses search.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const typing = (e.target as HTMLElement)?.closest('input, textarea, [contenteditable]');
      if ((e.key === '/' && !typing) || (e.key.toLowerCase() === 'k' && e.ctrlKey)) {
        e.preventDefault();
        search.current?.focus();
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  const selected = visible.find((g) => g.key === selectedKey) ?? null;

  const backupAll = async () => {
    setBulk(true);
    try {
      const done = await api.backupAllChanged();
      toast({ tone: 'success', title: `${plural(done.length, 'game')} backed up`, detail: 'Everything is protected.' });
      refresh();
    } catch (e) {
      toast({ tone: 'danger', title: 'Some backups failed', detail: errorText(e) });
    } finally {
      setBulk(false);
    }
  };

  return (
    <div className="library">
      <header className="page-head">
        <div>
          <div className="marker">LIBRARY</div>
          <h1>{lib ? plural(games.length, 'game') : 'Your games'}</h1>
          <div className="page-sub">
            {lib ? (
              <>
                <strong>{protectedCount}</strong> protected
                {attention.length > 0 && (
                  <>
                    {' · '}
                    <span className="tone-warning">{attention.length} need a backup</span>
                  </>
                )}
                {reviewCount > 0 && (
                  <>
                    {' · '}
                    <span className="tone-warning">{reviewCount} {reviewCount === 1 ? 'needs' : 'need'} a look</span>
                  </>
                )}
                {restorable > 0 && ` · ${restorable} ready to restore`}
              </>
            ) : (
              'Loading your library…'
            )}
          </div>
        </div>
        <div className="page-actions">
          <Button variant="ghost" icon={<RefreshCw size={16} className={scanning ? 'spin' : ''} />} onClick={scan} disabled={scanning}>
            {scanning ? 'Scanning…' : 'Scan'}
          </Button>
          <Button icon={<Plus size={16} />} onClick={() => openAddGame({})}>
            Add game
          </Button>
          <Button icon={<FileDown size={16} />} onClick={() => navigate('import')}>
            Import
          </Button>
          {attention.length > 0 && (
            <Button variant="primary" icon={<Save size={16} />} loading={bulk} onClick={backupAll}>
              Back up {attention.length} {attention.length === 1 ? 'game' : 'games'}
            </Button>
          )}
        </div>
      </header>

      {lib?.vaultError && (
        <div className="callout callout-danger library-alert" role="alert">
          <span>
            <strong>Backups are paused.</strong> {errorText(lib.vaultError)}
          </span>
          <Button size="sm" onClick={() => navigate('settings')}>
            Open settings
          </Button>
        </div>
      )}

      <div className="library-toolbar">
        <Segmented id="library-filter" label="Filter games" options={options} value={filter} onChange={setFilter} />
        <label className="search">
          <Search size={15} />
          <input
            ref={search}
            className="search-input"
            placeholder="Search games"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Escape') {
                setQuery('');
                search.current?.blur();
              }
              if (e.key === 'ArrowDown' || e.key === 'Enter') {
                e.preventDefault();
                document.querySelector<HTMLElement>('.carousel-track')?.focus();
              }
            }}
            aria-label="Search games"
          />
          {query ? (
            <button className="search-clear" onClick={() => setQuery('')} aria-label="Clear search">
              <X size={14} />
            </button>
          ) : (
            <kbd>/</kbd>
          )}
        </label>
      </div>

      {!lib ? (
        <div className="carousel-skeleton" aria-hidden="true">
          {Array.from({ length: 7 }, (_, i) => (
            <div key={i} className="skeleton-tile" style={{ animationDelay: `${i * 60}ms` }} />
          ))}
        </div>
      ) : games.length === 0 ? (
        <div className="empty">
          <div className="marker">NO GAMES</div>
          <h3>No games found yet</h3>
          <p>Scan again after installing games, or add a game and point Checkpoint at its save folder.</p>
          <div className="page-actions">
            <Button onClick={scan} loading={scanning} icon={<RefreshCw size={16} />}>
              Scan again
            </Button>
            <Button variant="primary" onClick={() => openAddGame({})} icon={<Plus size={16} />}>
              Add game
            </Button>
          </div>
        </div>
      ) : visible.length === 0 ? (
        <div className="empty">
          <h3>Nothing matches “{query}”</h3>
          <p>Try another name, or add the game yourself if Checkpoint didn't detect it.</p>
          <Button onClick={() => openAddGame({ title: query })} icon={<Plus size={16} />}>
            Add “{query}”
          </Button>
        </div>
      ) : (
        <>
          <Carousel games={visible} selectedKey={selectedKey} onSelect={select} onActivate={(g) => (needsBackup(g) || g.status === 'protected') && backup(g)} />
          <div className="carousel-meta">
            <span className="mono faint">
              {Math.max(1, visible.findIndex((g) => g.key === selectedKey) + 1)} / {visible.length}
            </span>
            <span className="faint">
              <kbd>←</kbd> <kbd>→</kbd> browse · <kbd>Enter</kbd> back up
            </span>
          </div>
          {selected && <GameDetail game={selected} />}
        </>
      )}
    </div>
  );
}
