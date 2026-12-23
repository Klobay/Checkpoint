import { useEffect, useRef, useState } from 'react';
import { AnimatePresence, motion } from 'motion/react';
import { AppWindow, Archive, ArrowLeftRight, Ellipsis, Pause, Pencil, Play, Plus, Save, Square, Star, Trash2, Undo2 } from 'lucide-react';
import type { GameView, ReviewChoice, SaveView } from '../../api';
import { useApp } from '../../app/store';
import { GameLogo } from '../../components/GameLogo';
import { errorText } from '../../lib/errors';
import { formatRelative, plural, statusLine, storeName } from '../../lib/format';
import { dur, ease } from '../../lib/motion';
import { saveMeta, switchMessage } from '../../lib/saves';
import { formatPlaytime } from '../../lib/stats';
import { useFavorite } from '../favorites/useFavorite';
import { canPlay } from '../play/play';
import { useChangeProgram, usePlay } from '../play/PlayButton';
import { useGamePause } from '../play/useGamePause';
import { useResume } from '../play/useResume';
import { useSaves } from '../saves/useSaves';
import { useSwitchSave } from '../saves/useSwitchSave';
import { useScreenshots } from '../screenshots/useScreenshots';
import { Hints } from './Hints';
import { NameEntry } from './Keyboard';
import { Sheet, type SheetItem } from './Sheet';
import { useConsole } from './consoleContext';
import { nextIndex } from './navigation';
import { useButtons } from './useButtons';

/** What lies on top of the game's screen. */
type Over =
  | { kind: 'more' }
  | { kind: 'save'; save: SaveView }
  | { kind: 'rename'; save: SaveView }
  | { kind: 'add' }
  | { kind: 'review' }
  | { kind: 'shot'; at: number };

const SHOTS = 24;

export function GameScreen({ gameKey, focusSaves }: { gameKey: string; focusSaves?: boolean }) {
  const { lib } = useApp();
  const game = lib?.games.find((g) => g.key === gameKey);
  return game ? <GameBody game={game} focusSaves={focusSaves} /> : null;
}

function GameBody({ game, focusSaves }: { game: GameView; focusSaves?: boolean }) {
  const { api, backup, backingUp, confirm, toast, refresh } = useApp();
  const { fx, open, back, openMenu, starting } = useConsole();
  const play = usePlay(game, () => starting(game.key));
  const resume = useResume(game);
  const fav = useFavorite(game);
  const pause = useGamePause(game);
  const program = useChangeProgram(game);
  const { saves, reload } = useSaves(game.key);
  const { switchTo, switching } = useSwitchSave(game, saves, reload);
  const { shots } = useScreenshots(game.key, SHOTS);
  const [over, setOver] = useState<Over | null>(null);

  const playable = canPlay(game);
  const review = game.status === 'needsReview';
  const canBackUp = game.status === 'protected' || game.status === 'changed' || game.status === 'neverBackedUp';
  const busy = backingUp.has(game.key);

  const fail = (title: string) => (e: unknown) => {
    fx('error');
    toast({ tone: 'danger', title, detail: errorText(e) });
  };
  const changed = () => {
    reload();
    return refresh();
  };
  const show = (o: Over) => {
    fx('select');
    setOver(o);
  };
  const close = () => {
    fx('back');
    setOver(null);
  };

  const runPlay = () => {
    if (!playable || play.busy || play.waiting) return fx('error');
    fx('select');
    play.run();
  };
  const backUp = async () => {
    if (busy) return;
    fx('select');
    const r = await backup(game);
    fx(r === 'failed' ? 'error' : 'switch');
  };
  const favorite = () => {
    fx('toggle');
    fav.toggle();
  };

  // The save in use changed: switched.
  const active = useRef(game.activeSave);
  useEffect(() => {
    if (active.current !== game.activeSave) fx('switch');
    active.current = game.activeSave;
  }, [game.activeSave, fx]);

  const addSave = (name: string) => {
    setOver(null);
    api.createSave(game.key, name, { kind: 'current' }).then(() => {
      fx('switch');
      toast({ tone: 'success', title: `${name} added`, detail: `A copy of ${game.activeSave} as it is now. Switch to it whenever you want.` });
      changed();
    }, fail("Couldn't add the save"));
  };
  const rename = (s: SaveView, name: string) => {
    setOver(null);
    fx('toggle');
    api.renameSave(game.key, s.id, name).then(changed, fail("Couldn't rename the save"));
  };
  const remove = async (s: SaveView) => {
    const ok = await confirm({
      title: `Delete ${s.name}?`,
      body: `${s.name} and its ${plural(s.versions, 'backup')} are deleted. The save you are playing is not touched.`,
      confirmLabel: 'Delete save',
      danger: true,
    });
    if (!ok) return;
    setOver(null);
    api.deleteSave(game.key, s.id).then(changed, fail("Couldn't delete the save"));
  };
  const answer = (choice: ReviewChoice) => {
    setOver(null);
    api.resolveReview(game.key, choice).then((kept) => {
      fx('switch');
      toast({ tone: 'success', title: `Kept as ${kept}`, detail: `You're now playing ${kept}.` });
      changed();
    }, fail("Couldn't keep the files"));
  };

  const nav = useButtons<HTMLElement>({
    name: `game:${game.key}`,
    active: over === null,
    on: { b: back, menu: openMenu, x: runPlay, y: favorite, view: () => open({ id: 'search' }) },
  });

  // Opened for its saves: start on one to switch to, once they are there.
  const placed = useRef(!focusSaves);
  useEffect(() => {
    if (placed.current || !saves) return;
    placed.current = true;
    const to = saves.find((s) => !s.active) ?? saves[0];
    if (to) nav.ref.current?.querySelector<HTMLElement>(`[data-id="save:${to.id}"]`)?.focus();
  }, [saves, nav.ref]);

  const more: SheetItem[] = [
    { label: fav.on ? 'Remove from favorites' : 'Add to favorites', icon: Star, run: () => (favorite(), setOver(null)) },
    ...(game.launch === 'program' && !game.running
      ? [{ label: 'Choose what Play starts', icon: AppWindow, run: () => (fx('select'), setOver(null), program.open()) }]
      : []),
    ...(game.installed && pause.pauses !== null
      ? [
          {
            label: 'Pause behind Checkpoint',
            detail: 'Turn this off for online games.',
            icon: Pause,
            value: pause.pauses ? 'On' : 'Off',
            run: () => (fx('toggle'), pause.change(pause.pauses ? 'dontPause' : 'pause')),
          },
        ]
      : []),
  ];

  const saveItems = (s: SaveView): SheetItem[] => [
    ...(!s.active && game.canSwitch && !game.running && !review
      ? [{ label: 'Switch to this save', icon: ArrowLeftRight, run: () => (fx('select'), setOver(null), switchTo(s)) }]
      : []),
    { label: 'Backups', icon: Archive, value: String(s.versions), run: () => (setOver(null), open({ id: 'backups', key: game.key, slot: s.id })) },
    { label: 'Rename', icon: Pencil, run: () => show({ kind: 'rename', save: s }) },
    ...(s.active ? [] : [{ label: 'Delete', icon: Trash2, danger: true, run: () => (fx('select'), remove(s)) }]),
  ];
  const saveText = (s: SaveView) =>
    s.active
      ? "This is the save in the game's folder now."
      : review
        ? 'Answer the question about the save folder first, then you can switch.'
        : !game.canSwitch
          ? "Windows keeps this game's saves in a protected place, so Checkpoint can't switch them. Backups still work."
          : game.running
            ? 'Stop the game to switch saves.'
            : switchMessage(game, game.activeSave, s.name);

  return (
    <>
      <section className="console-scroll console-page" data-scroll {...nav}>
        <div className="console-game-head">
          <GameLogo game={game} className="console-game-logo" />
          <h1 className="console-title">{game.title}</h1>
          <p className="console-meta">
            {game.running ? <span className="console-live">Playing now</span> : <span>{storeName(game.store)}</span>}
            {fav.on && (
              <span>
                <Star aria-hidden="true" fill="currentColor" /> Favorite
              </span>
            )}
            {game.playtimeSecs > 0 && <span>{formatPlaytime(game.playtimeSecs)} played</span>}
            <span>{statusLine(game)}</span>
          </p>
        </div>

        <div className="console-actions">
          {game.running && (
            <button className="console-btn is-primary" data-nav data-id="resume" data-first tabIndex={-1} onClick={() => (fx('select'), void resume.run())}>
              <Play fill="currentColor" aria-hidden="true" /> Resume
            </button>
          )}
          {playable && (
            <button
              className={`console-btn${game.running ? '' : ' is-primary'}`}
              data-nav
              data-id="play"
              data-first
              tabIndex={-1}
              aria-disabled={play.busy || play.waiting}
              onClick={runPlay}
            >
              {game.running ? <Square fill="currentColor" aria-hidden="true" /> : <Play fill="currentColor" aria-hidden="true" />} {play.label}
            </button>
          )}
          {canBackUp && (
            <button className="console-btn" data-nav data-id="backup" tabIndex={-1} aria-disabled={busy} onClick={backUp}>
              <Save aria-hidden="true" /> {busy ? 'Backing up' : 'Back up now'}
            </button>
          )}
          {game.backupCount > 0 && (
            <button className="console-btn" data-nav data-id="backups" tabIndex={-1} onClick={() => open({ id: 'backups', key: game.key })}>
              <Undo2 aria-hidden="true" /> {game.status === 'restorable' ? 'Restore a backup' : 'Backups'}
            </button>
          )}
          <button className="console-btn is-icon" data-nav data-id="more" tabIndex={-1} onClick={() => show({ kind: 'more' })} aria-label="More">
            <Ellipsis aria-hidden="true" />
          </button>
        </div>

        {review && saves && (
          <div className="console-review">
            <h2 className="console-heading">Which save is in the folder now?</h2>
            <p className="console-text">
              The save folder changed after you switched, but {game.title} hasn't run since. The files probably came from a cloud or another PC. Nothing was
              overwritten.
            </p>
            <div className="console-actions">
              {saves.map((s) => (
                <button
                  key={s.id}
                  className="console-btn"
                  data-nav
                  data-id={`is:${s.id}`}
                  tabIndex={-1}
                  onClick={() => (fx('select'), answer({ kind: 'save', id: s.id }))}
                >
                  It's {s.name}
                </button>
              ))}
              <button className="console-btn" data-nav data-id="is:new" tabIndex={-1} onClick={() => show({ kind: 'review' })}>
                Keep as a new save
              </button>
            </div>
          </div>
        )}

        <h2 className="console-heading">Saves</h2>
        <div className="console-cards">
          {saves === null && <div className="console-card is-loading" />}
          {saves?.map((s) => (
            <button
              key={s.id}
              className={`console-card${s.active ? ' is-active' : ''}`}
              data-nav
              data-id={`save:${s.id}`}
              tabIndex={-1}
              onClick={() => (switching ? fx('error') : show({ kind: 'save', save: s }))}
            >
              <strong>{s.name}</strong>
              <span>
                {switching === s.id ? 'Switching to it' : s.active ? 'Playing now' : s.updated ? `Updated ${formatRelative(s.updated)}` : 'No files yet'}
              </span>
            </button>
          ))}
          {saves && game.fileCount > 0 && !review && (
            <button className="console-card is-add" data-nav data-id="add" tabIndex={-1} onClick={() => show({ kind: 'add' })}>
              <Plus aria-hidden="true" /> Add a save
            </button>
          )}
        </div>

        {shots && shots.length > 0 && (
          <>
            <h2 className="console-heading">Screenshots</h2>
            <div className="console-shots">
              {shots.map((s, at) => (
                <button key={s.name} className="console-shot" data-nav data-id={`shot:${s.name}`} tabIndex={-1} onClick={() => show({ kind: 'shot', at })}>
                  <img
                    src={api.screenshotUrl(game.key, s.name, true)}
                    alt={`Screenshot of ${game.title}, taken ${formatRelative(s.taken)}`}
                    loading="lazy"
                    draggable={false}
                  />
                </button>
              ))}
            </div>
          </>
        )}
      </section>

      <Hints
        hints={[
          { action: 'a', label: 'Select' },
          playable && { action: 'x', label: game.running ? 'Stop' : 'Play', run: runPlay },
          { action: 'y', label: fav.on ? 'Remove favorite' : 'Favorite', run: favorite },
          { action: 'b', label: 'Back', run: back },
          { action: 'menu', label: 'Menu', run: openMenu },
        ]}
      />
      {play.picker}
      {program.picker}

      <AnimatePresence>
        {over?.kind === 'more' && <Sheet key="more" title={game.title} items={more} onClose={close} />}
        {over?.kind === 'save' && (
          <Sheet key="save" title={over.save.name} items={saveItems(over.save)} onClose={close}>
            <p className="console-dim">{saveMeta(over.save)}</p>
            <p>{saveText(over.save)}</p>
          </Sheet>
        )}
        {over?.kind === 'add' && (
          <NameEntry
            key="add"
            title="Name the new save"
            hint={`It starts as a copy of ${game.activeSave}, exactly as it is now.`}
            confirm="Add save"
            onDone={addSave}
            onClose={close}
          />
        )}
        {over?.kind === 'rename' && (
          <NameEntry
            key="rename"
            title={`Rename ${over.save.name}`}
            initial={over.save.name}
            confirm="Rename"
            onDone={(name) => rename(over.save, name)}
            onClose={close}
          />
        )}
        {over?.kind === 'review' && (
          <NameEntry
            key="review"
            title="Name the new save"
            hint="The files in the folder now are kept under this name."
            confirm="Keep"
            onDone={(name) => answer({ kind: 'new', name })}
            onClose={close}
          />
        )}
        {over?.kind === 'shot' && shots && <Viewer key="shot" game={game} names={shots.map((s) => s.name)} at={over.at} onClose={close} />}
      </AnimatePresence>
    </>
  );
}

/** Screenshots, one at a time over the whole screen. */
function Viewer({ game, names, at, onClose }: { game: GameView; names: string[]; at: number; onClose(): void }) {
  const { api } = useApp();
  const { fx } = useConsole();
  const [i, setI] = useState(at);
  const go = (delta: number) => {
    const next = nextIndex(i, delta, names.length);
    fx(next === i ? 'edge' : 'move');
    setI(next);
  };
  const nav = useButtons<HTMLDivElement>({
    on: { b: onClose, lb: () => go(-1), rb: () => go(1) },
    before: (a) => (a === 'left' || a === 'right' ? (go(a === 'left' ? -1 : 1), true) : a === 'up' || a === 'down' || a === 'a'),
  });
  return (
    <motion.div
      className="console-viewer"
      role="dialog"
      aria-label="Screenshot"
      initial={{ opacity: 0 }}
      animate={{ opacity: 1, transition: { duration: dur.slow, ease } }}
      exit={{ opacity: 0, transition: { duration: dur.fast, ease } }}
      {...nav}
    >
      <img src={api.screenshotUrl(game.key, names[Math.min(i, names.length - 1)])} alt={`Screenshot of ${game.title}`} draggable={false} />
      <Hints hints={[names.length > 1 && { action: ['left', 'right'], label: `${i + 1} of ${names.length}` }, { action: 'b', label: 'Back', run: onClose }]} />
    </motion.div>
  );
}
