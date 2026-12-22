import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { motion, useReducedMotion } from 'motion/react';
import { Plus, RefreshCw, Search, Star, X } from 'lucide-react';
import { CountUp } from '../../components/CountUp';
import { useApp } from '../../app/store';
import type { GameView } from '../../api';
import { Button } from '../../components/Button';
import { Cover } from '../../components/Cover';
import { Select } from '../../components/Select';
import { StatusDot } from '../../components/StatusDot';
import { plural, statusLine, statusTone } from '../../lib/format';
import { filterGames, hasLauncher, launcherCounts, sortGames, SORTS, toSortBy, type SortBy } from '../../lib/library';
import { useImageMenu } from '../../features/art/ImageMenu';
import { errorText } from '../../lib/errors';
import { dur, ease } from '../../lib/motion';
import { setExpandOrigin } from '../../lib/expand';

/** Library scroll position, kept while a game's page is open. */
let savedScroll = 0;
const SORT_KEY = 'checkpoint.librarySort';

/** Every game as a cover grid. A click opens the game's page. */
export function Library() {
  const { lib, launcher, showLauncher, openGame, selectedKey, scan, scanning, openAddGame, navigate, prevRoute } = useApp();
  // Back from a game: no entrance for the grid, the game's cover flies home instead.
  const returning = useRef(prevRoute === 'game').current;
  const [query, setQuery] = useState('');
  const search = useRef<HTMLInputElement>(null);
  const grid = useRef<HTMLDivElement>(null);
  const root = useRef<HTMLDivElement>(null);
  const reduce = useReducedMotion();

  const games = lib?.games ?? [];
  const [sort, setSort] = useState(() => toSortBy(localStorage.getItem(SORT_KEY)));
  const visible = useMemo(() => filterGames(sortGames(games, sort), launcher, query), [games, sort, launcher, query]);
  const sortBy = (v: SortBy) => {
    setSort(v);
    localStorage.setItem(SORT_KEY, v);
  };
  const title = launcher === 'favorites' ? 'Favorites' : 'Library';
  const backedUp = visible.filter((g) => g.status === 'protected').length;

  // A launcher with no games left (e.g. after a scan) falls back to every game.
  useEffect(() => {
    if (lib && !hasLauncher(games, launcher)) showLauncher('all');
  }, [lib, launcher, games, showLauncher]);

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

  // Coming back from a game's page: same scroll position, focus on that game.
  useLayoutEffect(() => {
    const scroller = root.current?.closest('.screen');
    if (scroller && returning) scroller.scrollTop = savedScroll;
    const keep = () => {
      if (scroller) savedScroll = scroller.scrollTop;
    };
    scroller?.addEventListener('scroll', keep, { passive: true });
    if (selectedKey) {
      const el = grid.current?.querySelector<HTMLElement>(`[data-key="${CSS.escape(selectedKey)}"]`);
      if (!returning) el?.scrollIntoView({ block: 'nearest' });
      el?.focus({ preventScroll: true });
    }
    return () => scroller?.removeEventListener('scroll', keep);
    // Only on arrival.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // Arrow keys move between covers; the grid's column count comes from CSS.
  const onGridKey = (e: React.KeyboardEvent) => {
    const cards = Array.from(grid.current?.querySelectorAll<HTMLElement>('.game-card') ?? []);
    const i = cards.indexOf(document.activeElement as HTMLElement);
    if (i < 0) return;
    const cols = getComputedStyle(grid.current!).gridTemplateColumns.split(' ').length;
    const to: Record<string, number> = {
      ArrowRight: i + 1,
      ArrowLeft: i - 1,
      ArrowDown: i + cols,
      ArrowUp: i - cols,
      Home: 0,
      End: cards.length - 1,
    };
    if (!(e.key in to)) return;
    e.preventDefault();
    if (e.key === 'ArrowUp' && i < cols) return search.current?.focus();
    cards[Math.max(0, Math.min(cards.length - 1, to[e.key]))]?.focus();
  };

  return (
    <div ref={root} className={`library${returning ? ' is-returning' : ''}`}>
      <header className="page-head">
        <div>
          <h1>{title}</h1>
          <div className="page-sub">
            {lib ? (
              <>
                {plural(visible.length, 'game')} ·{' '}
                <strong>
                  <CountUp value={backedUp} />
                </strong>{' '}
                backed up
              </>
            ) : (
              'Loading your library…'
            )}
          </div>
        </div>
        <div className="page-actions">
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
                  grid.current?.querySelector<HTMLElement>('.game-card')?.focus();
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
          <div className="library-sort">
            <span id="library-sort" className="sr-only">
              Sort by
            </span>
            <Select labelId="library-sort" value={sort} options={SORTS} onChange={sortBy} />
          </div>
          <Button variant="ghost" icon={<RefreshCw size={16} />} onClick={scan} loading={scanning}>
            Scan
          </Button>
          <Button icon={<Plus size={16} />} onClick={() => openAddGame({})}>
            Add game
          </Button>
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

      {lib && games.length > 0 && launcher !== 'favorites' && (
        <div className="launcher-tags" role="group" aria-label="Launchers">
          {launcherCounts(games).map((l) => (
            <button
              key={l.value}
              className={`launcher-tag${launcher === l.value ? ' is-active' : ''}`}
              aria-pressed={launcher === l.value}
              onClick={() => showLauncher(l.value)}
            >
              {l.label}
              <span className="launcher-tag-count">{l.count}</span>
            </button>
          ))}
        </div>
      )}

      {!lib ? (
        <div className="game-grid" aria-hidden="true">
          {Array.from({ length: 10 }, (_, i) => (
            <div key={i} className="skeleton-tile" style={{ animationDelay: `${i * 60}ms` }} />
          ))}
        </div>
      ) : games.length === 0 ? (
        <div className="empty">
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
      ) : visible.length === 0 && launcher === 'favorites' && !query ? (
        <div className="empty">
          <Star size={28} className="empty-icon" />
          <h3>No favorites yet</h3>
          <p>Open a game and press the star next to its actions. Favorites show first everywhere, and in console mode too.</p>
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
        <div key={launcher} ref={grid} className="game-grid" role="list" aria-label={title} onKeyDown={onGridKey}>
          {visible.map((g, i) => (
            <GameCard
              key={g.key}
              game={g}
              index={i}
              entrance={reduce ? 'none' : !returning ? 'rise' : g.key === selectedKey ? 'none' : 'fade'}
              onOpen={() => openGame(g.key)}
            />
          ))}
        </div>
      )}
    </div>
  );
}

/** rise: first visit, staggered. fade: back from a game, around the cover flying home. */
type Entrance = 'rise' | 'fade' | 'none';

function GameCard({ game, index, entrance, onOpen }: { game: GameView; index: number; entrance: Entrance; onOpen(): void }) {
  const tone = statusTone(game.status);
  const images = useImageMenu(game);
  return (
    <motion.div
      role="listitem"
      initial={entrance === 'rise' ? { opacity: 0, y: 6 } : entrance === 'fade' ? { opacity: 0 } : false}
      animate={{ opacity: 1, y: 0, transition: { duration: dur.slow, ease, delay: entrance === 'rise' ? Math.min(index, 12) * 0.015 : 0 } }}
    >
      <button
        className="game-card"
        data-key={game.key}
        onClick={(e) => {
          // Remember where the cover is: the game's page grows out of it. Measure it flat,
          // without the hover tilt and lift, so it matches the card when the page shrinks back.
          const el = e.currentTarget.querySelector<HTMLElement>('.game-card-art');
          if (el) {
            el.style.transition = 'none';
            for (const v of ['--rx', '--ry']) el.style.removeProperty(v);
            el.style.setProperty('--lift', '0px');
          }
          const art = el?.getBoundingClientRect();
          const screen = e.currentTarget.closest('.screen')?.getBoundingClientRect();
          setExpandOrigin(art && screen ? { key: game.key, card: art, screen } : null);
          onOpen();
        }}
        aria-label={`${game.title}, ${statusLine(game)}`}
        onContextMenu={images.open('cover')}
        onPointerMove={(e) => {
          // Tilt toward the mouse (at most 6°) and move the highlight with it.
          if (e.pointerType !== 'mouse') return;
          const art = e.currentTarget.querySelector<HTMLElement>('.game-card-art');
          const r = art?.getBoundingClientRect();
          if (!art || !r) return;
          const px = Math.min(1, Math.max(0, (e.clientX - r.left) / r.width));
          const py = Math.min(1, Math.max(0, (e.clientY - r.top) / r.height));
          art.style.setProperty('--ry', `${((px - 0.5) * 12).toFixed(2)}deg`);
          art.style.setProperty('--rx', `${((0.5 - py) * 12).toFixed(2)}deg`);
          art.style.setProperty('--mx', `${(px * 100).toFixed(1)}%`);
          art.style.setProperty('--my', `${(py * 100).toFixed(1)}%`);
        }}
        onPointerLeave={(e) => {
          const art = e.currentTarget.querySelector<HTMLElement>('.game-card-art');
          for (const v of ['--rx', '--ry', '--mx', '--my']) art?.style.removeProperty(v);
        }}
      >
        <div className="game-card-art">
          <Cover game={game} eager={index < 12} />
          {!game.installed && game.status !== 'noSaves' && <span className="tile-flag">Not installed</span>}
          {game.favorite && (
            <span className="tile-fav" aria-label="Favorite">
              <Star size={12} fill="currentColor" />
            </span>
          )}
        </div>
        <div className="game-card-title truncate">{game.title}</div>
        <div className={`game-card-status tone-${tone}`}>
          <StatusDot tone={tone} />
          <span className="truncate">{statusLine(game)}</span>
        </div>
      </button>
      {images.menu}
    </motion.div>
  );
}
