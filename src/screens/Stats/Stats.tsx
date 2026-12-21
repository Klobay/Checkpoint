import { useEffect, useMemo, useState } from 'react';
import { motion } from 'motion/react';
import { BarChart3 } from 'lucide-react';
import { useApp } from '../../app/store';
import type { Playtime } from '../../api';
import { CountUp } from '../../components/CountUp';
import { Cover } from '../../components/Cover';
import { formatRelative } from '../../lib/format';
import { stagger } from '../../lib/motion';
import { computeStats, formatPlaytime } from '../../lib/stats';

export function usePlaytime() {
  const { api, lib } = useApp();
  const [playtime, setPlaytime] = useState<Playtime | null>(null);
  useEffect(() => {
    let live = true;
    api.getPlaytime().then((p) => live && setPlaytime(p), () => live && setPlaytime({ games: {}, sessions: [] }));
    return () => {
      live = false;
    };
  }, [api, lib]);
  return playtime;
}

export function Stats() {
  const { lib, openGame } = useApp();
  const playtime = usePlaytime();
  const games = useMemo(() => lib?.games ?? [], [lib]);
  const stats = useMemo(() => (playtime ? computeStats(playtime, games) : null), [playtime, games]);
  const peak = Math.max(1, ...(stats?.days.map((d) => d.seconds) ?? [1]));
  const most = stats?.top[0]?.seconds ?? 1;

  return (
    <div className="stats">
      <header className="page-head">
        <div>
          <h1>Stats</h1>
          <div className="page-sub">Time played, counted while a game's program runs.</div>
        </div>
      </header>

      {stats && stats.sessions === 0 ? (
        <div className="empty">
          <BarChart3 size={28} className="empty-icon" />
          <h3>No playtime yet</h3>
          <p>Play a game, from Checkpoint or its launcher, and the time shows up here once you close it.</p>
        </div>
      ) : (
        <>
          <div className="stats-tiles">
            <Tile label="This week" value={stats?.weekSeconds ?? 0} time />
            <Tile label="All time" value={stats?.totalSeconds ?? 0} time />
            <Tile label="Sessions" value={stats?.sessions ?? 0} />
            <Tile label="Games played" value={stats?.gamesPlayed ?? 0} />
          </div>

          <section className="stats-card">
            <h2 className="section-label">Last 7 days</h2>
            <div className="stats-week" role="list">
              {(stats?.days ?? []).map((d, i) => (
                <div key={d.date.toISOString()} className={`stats-day${i === 6 ? ' is-today' : ''}`} role="listitem" title={formatPlaytime(d.seconds)}>
                  <span className="stats-day-value">{d.seconds ? formatPlaytime(d.seconds) : ''}</span>
                  <span className="stats-day-track">
                    <motion.span
                      className="stats-day-bar"
                      initial={{ scaleY: 0 }}
                      animate={{ scaleY: d.seconds / peak }}
                      transition={{ duration: 0.4, ease: [0.2, 0.8, 0.2, 1], delay: i * 0.03 }}
                    />
                  </span>
                  <span className="stats-day-label">{i === 6 ? 'Today' : d.label}</span>
                </div>
              ))}
            </div>
          </section>

          <div className="stats-split">
            <section className="stats-card">
              <h2 className="section-label">Most played</h2>
              <ul className="stats-list">
                {(stats?.top ?? []).slice(0, 8).map((g, i) => {
                  const game = games.find((x) => x.key === g.key);
                  return (
                    <motion.li key={g.key} {...stagger(i)}>
                      <button className="stats-game" onClick={() => game && openGame(g.key)} disabled={!game}>
                        {game ? <Cover game={game} className="stats-cover" /> : <span className="stats-cover" />}
                        <span className="stats-game-main">
                          <span className="stats-game-title truncate">{g.title}</span>
                          <span className="stats-game-track">
                            <span style={{ transform: `scaleX(${g.seconds / most})` }} />
                          </span>
                        </span>
                        <span className="stats-game-time">{formatPlaytime(g.seconds)}</span>
                      </button>
                    </motion.li>
                  );
                })}
              </ul>
            </section>
            <section className="stats-card">
              <h2 className="section-label">Recent sessions</h2>
              <ul className="stats-list">
                {(stats?.recent ?? []).map((s, i) => (
                  <motion.li key={`${s.key}-${s.start}`} className="stats-session" {...stagger(i)}>
                    <span className="stats-game-main">
                      <span className="stats-game-title truncate">{s.title}</span>
                      <span className="faint">{formatRelative(s.start)}</span>
                    </span>
                    <span className="stats-game-time">{formatPlaytime(s.seconds)}</span>
                  </motion.li>
                ))}
              </ul>
            </section>
          </div>
        </>
      )}
    </div>
  );
}

function Tile({ label, value, time }: { label: string; value: number; time?: boolean }) {
  return (
    <div className="stats-tile">
      <span className="stats-tile-label">{label}</span>
      <span className="stats-tile-value">
        <CountUp value={value} format={time ? formatPlaytime : undefined} />
      </span>
    </div>
  );
}
