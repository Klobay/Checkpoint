import { useMemo, useState } from 'react';
import { useApp } from '../../app/store';
import { Cover } from '../../components/Cover';
import { Hints } from './Hints';
import { Keys } from './Keyboard';
import { useConsole } from './consoleContext';
import { typeKey } from './typing';
import { rowGames, searchGames, tabGames } from './navigation';
import { useButtons } from './useButtons';

const MAX = 40;

/** Find a game by typing with the controller or a keyboard. */
export function SearchScreen() {
  const { lib } = useApp();
  const { fx, back, open, openMenu, searched } = useConsole();
  const games = useMemo(() => lib?.games ?? [], [lib]);
  const [text, setTextState] = useState(searched.current);
  const setText = (next: string) => {
    // Still there after looking at a game.
    searched.current = next;
    setTextState(next);
  };
  const query = text.trim();
  const found = useMemo(() => (query ? searchGames(games, query).slice(0, MAX) : rowGames(tabGames(games, 'recent'), 8)), [games, query]);
  const type = (key: string) => setText(typeKey(text, key, 40));
  const nav = useButtons<HTMLElement>({ name: 'search', on: { b: back, menu: openMenu, x: () => type('delete'), y: () => type('space') } });
  return (
    <>
      <section className="console-search" {...nav}>
        <div className="console-search-type">
          <h1 className="console-page-title">Search</h1>
          <div className="console-input" aria-live="polite">
            {text}
            <i aria-hidden="true" />
          </div>
          <Keys text={text} setText={setText} max={40} onEnter={() => (query && found[0] ? open({ id: 'game', key: found[0].key }) : fx('edge'))} />
        </div>
        <div className="console-scroll console-search-found" data-scroll>
          <h2 className="console-heading">{!query ? 'Recent' : found.length ? 'Games' : `No game called “${query}”`}</h2>
          <div className="console-grid">
            {found.map((g) => (
              <button
                key={g.key}
                className="console-tile is-small"
                data-nav
                data-id={g.key}
                tabIndex={-1}
                aria-label={g.title}
                onClick={() => open({ id: 'game', key: g.key })}
              >
                <Cover game={g} eager />
              </button>
            ))}
          </div>
        </div>
      </section>
      <Hints
        hints={[
          { action: 'a', label: 'Select' },
          { action: 'x', label: 'Delete', key: 'Backspace', run: () => type('delete') },
          { action: 'y', label: 'Space', key: 'Space bar', run: () => type('space') },
          { action: 'b', label: 'Back', run: back },
        ]}
      />
    </>
  );
}
