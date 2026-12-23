import { useMemo } from 'react';
import { useApp } from '../../app/store';
import { Cover } from '../../components/Cover';
import { plural } from '../../lib/format';
import { computeStats, formatPlaytime } from '../../lib/stats';
import { usePlaytime } from '../../screens/Stats/Stats';

/** How long you played: this week by day, and the games you played most. */
export function ConsoleStats() {
  const { lib } = useApp();
  const playtime = usePlaytime();
  const games = useMemo(() => lib?.games ?? [], [lib]);
  const stats = useMemo(() => (playtime ? computeStats(playtime, games) : null), [playtime, games]);
  if (!stats) return <section className="console-stats" />;
  if (stats.sessions === 0) return <p className="console-empty console-page">Play a game and the time shows up here once you close it.</p>;
  const peak = Math.max(1, ...stats.days.map((d) => d.seconds));
  const most = Math.max(1, stats.top[0]?.seconds ?? 1);
  return (
    <section className="console-stats">
      <div className="console-stats-week">
        <h1 className="console-title">{formatPlaytime(stats.weekSeconds)}</h1>
        <p className="console-meta">
          played in the last 7 days. {formatPlaytime(stats.totalSeconds)} in all, over {plural(stats.sessions, 'session')} of{' '}
          {plural(stats.gamesPlayed, 'game')}.
        </p>
        <div className="console-days">
          {stats.days.map((d, i) => (
            <div key={d.date.toISOString()} className={i === 6 ? 'is-today' : undefined} title={formatPlaytime(d.seconds)}>
              <span style={{ '--part': d.seconds / peak } as React.CSSProperties} />
              {i === 6 ? 'Today' : d.label}
            </div>
          ))}
        </div>
      </div>
      <div className="console-stats-top">
        <h2 className="console-heading">Most played</h2>
        <ul>
          {stats.top.slice(0, 5).map((g) => {
            const game = games.find((x) => x.key === g.key);
            return (
              <li key={g.key}>
                <span className="console-thumb">{game && <Cover game={game} />}</span>
                <span className="console-most">
                  <span>{g.title}</span>
                  <i style={{ '--part': g.seconds / most } as React.CSSProperties} />
                </span>
                <span className="console-dim">{formatPlaytime(g.seconds)}</span>
              </li>
            );
          })}
        </ul>
      </div>
    </section>
  );
}
