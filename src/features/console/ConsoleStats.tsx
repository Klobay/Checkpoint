import { useMemo } from 'react';
import { motion } from 'motion/react';
import { useApp } from '../../app/store';
import { Cover } from '../../components/Cover';
import { dur, ease } from '../../lib/motion';
import { computeStats, formatPlaytime } from '../../lib/stats';
import { usePlaytime } from '../../screens/Stats/Stats';
import { Glyph } from './Glyph';
import { useConsole, type HandlerRef } from './consoleContext';
import type { Family } from './navigation';

const fade = { duration: dur.slow, ease };

interface Props {
  family: Family;
  handler: HandlerRef;
  switchTab(delta: number): void;
  openMenu(): void;
  exit(): void;
  paused: boolean;
}

export function ConsoleStats({ family, handler, switchTab, openMenu, exit, paused }: Props) {
  const { lib } = useApp();
  const { fx } = useConsole();
  const playtime = usePlaytime();
  const games = useMemo(() => lib?.games ?? [], [lib]);
  const stats = useMemo(() => (playtime ? computeStats(playtime, games) : null), [playtime, games]);
  const peak = Math.max(1, ...(stats?.days.map((d) => d.seconds) ?? [1]));
  const most = stats?.top[0]?.seconds ?? 1;

  if (!paused) {
    handler.current = (a, from) => {
      if (a === 'lb' || a === 'rb') switchTab(a === 'lb' ? -1 : 1);
      else if (a === 'menu') openMenu();
      else if (a === 'b' && from === 'keyboard') exit();
      else if (a !== 'a') fx('edge');
    };
  }

  return (
    <>
      <motion.section className="console-stats" initial={{ opacity: 0, y: 12 }} animate={{ opacity: 1, y: 0, transition: fade }}>
        {stats && stats.sessions === 0 ? (
          <p className="console-empty">Play a game and the time shows up here once you close it.</p>
        ) : (
          <>
            <div className="console-stats-tiles">
              <Tile label="This week" value={formatPlaytime(stats?.weekSeconds ?? 0)} />
              <Tile label="All time" value={formatPlaytime(stats?.totalSeconds ?? 0)} />
              <Tile label="Sessions" value={String(stats?.sessions ?? 0)} />
              <Tile label="Games played" value={String(stats?.gamesPlayed ?? 0)} />
            </div>
            <div className="console-stats-body">
              <div className="console-stats-panel">
                <h2 className="console-stats-heading">Last 7 days</h2>
                <div className="console-stats-week">
                  {(stats?.days ?? []).map((d, i) => (
                    <div key={d.date.toISOString()} className={`console-stats-day${i === 6 ? ' is-today' : ''}`}>
                      <span className="console-stats-day-track">
                        <motion.span initial={{ scaleY: 0 }} animate={{ scaleY: d.seconds / peak }} transition={{ ...fade, delay: i * 0.03 }} />
                      </span>
                      <span className="console-stats-day-label">{i === 6 ? 'Today' : d.label}</span>
                    </div>
                  ))}
                </div>
              </div>
              <div className="console-stats-panel">
                <h2 className="console-stats-heading">Most played</h2>
                <ul className="console-stats-top">
                  {(stats?.top ?? []).slice(0, 5).map((g) => {
                    const game = games.find((x) => x.key === g.key);
                    return (
                      <li key={g.key}>
                        <span className="console-stats-cover">{game && <Cover game={game} />}</span>
                        <span className="console-stats-game">
                          <span className="console-stats-title">{g.title}</span>
                          <span className="console-stats-track">
                            <span style={{ transform: `scaleX(${g.seconds / most})` }} />
                          </span>
                        </span>
                        <span className="console-stats-time">{formatPlaytime(g.seconds)}</span>
                      </li>
                    );
                  })}
                </ul>
              </div>
            </div>
          </>
        )}
      </motion.section>
      <footer className="console-hints">
        <span className="console-hint">
          <Glyph action="lb" family={family} />
          <Glyph action="rb" family={family} />
          <span>Tabs</span>
        </span>
        <button className="console-hint" onClick={openMenu} tabIndex={-1}>
          <Glyph action="menu" family={family} />
          <span>Menu</span>
        </button>
      </footer>
    </>
  );
}

function Tile({ label, value }: { label: string; value: string }) {
  return (
    <div className="console-stats-tile">
      <span>{label}</span>
      <strong>{value}</strong>
    </div>
  );
}
