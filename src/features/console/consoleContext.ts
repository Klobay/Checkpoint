import { createContext, useContext } from 'react';
import type { Settings } from '../../api';
import { playSound, rumble, type Sound } from './sounds';
import type { Action, Family } from './navigation';

/** A screen of console mode. Home is at the bottom; the others lie on top of it, and B takes the top one away. */
export type Screen =
  | { id: 'home' }
  | { id: 'game'; key: string; saves?: boolean }
  | { id: 'backups'; key: string; slot?: string }
  | { id: 'search' }
  | { id: 'notices' }
  | { id: 'settings' };

/** What is in front and gets the controller. */
export type Layer = 'screen' | 'menu' | 'starting';

/** The controller goes to whatever is in front. */
export type Handler = (a: Action, from: Family) => void;

/** What every part of console mode shares. */
export interface ConsoleContextValue {
  /** A sound, and vibration, for a moment. */
  fx(sound: Sound): void;
  settings: Settings | null;
  saveSettings(next: Settings): void;
  /** Which buttons to draw. */
  family: Family;
  handler: React.RefObject<Handler>;
  /** Set while text is typed: a real keyboard's letters go there (see `useConsoleInput`). */
  typing: React.RefObject<((key: string) => boolean) | null>;
  layer: Layer;
  open(screen: Screen): void;
  back(): void;
  openMenu(): void;
  /** Play was pressed: show that the game is on its way. */
  starting(gameKey: string): void;
  exit(): void;
  /** What was typed in the search last. */
  searched: React.RefObject<string>;
  /** The focused button of each screen, by `data-id`, for when it comes back in front. */
  focused: Map<string, string>;
}

const nothing = () => {};
export const ConsoleContext = createContext<ConsoleContextValue>({
  fx: nothing,
  settings: null,
  saveSettings: nothing,
  family: 'keyboard',
  handler: { current: nothing },
  typing: { current: null },
  layer: 'screen',
  open: nothing,
  back: nothing,
  openMenu: nothing,
  starting: nothing,
  exit: nothing,
  searched: { current: '' },
  focused: new Map(),
});
export const useConsole = () => useContext(ConsoleContext);

/** Sound (and vibration) for a moment, as the console settings say. Sounds stay on until the settings have loaded. */
export function feedback(settings: Settings | null) {
  return (sound: Sound) => {
    playSound(sound, { enabled: settings?.consoleSounds ?? true, volume: settings?.consoleVolume ?? 70 });
    if (settings?.consoleVibration ?? true) rumble(sound);
  };
}
