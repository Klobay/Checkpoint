import { createContext, useContext } from 'react';
import type { Settings } from '../../api';
import { playSound, rumble, type Sound } from './sounds';
import type { Action, Family } from './navigation';

/** What every console screen shares: sounds, the console settings, and saving them. */
export interface ConsoleContextValue {
  fx(sound: Sound): void;
  settings: Settings | null;
  saveSettings(next: Settings): void;
}

export const ConsoleContext = createContext<ConsoleContextValue>({ fx: () => {}, settings: null, saveSettings: () => {} });
export const useConsole = () => useContext(ConsoleContext);

/** Sound (and vibration) for a moment, as the console settings say. Sounds stay on until the settings have loaded. */
export function feedback(settings: Settings | null) {
  return (sound: Sound) => {
    playSound(sound, { enabled: settings?.consoleSounds ?? true, volume: settings?.consoleVolume ?? 70 });
    if (settings?.consoleVibration ?? true) rumble(sound);
  };
}

/** The controller goes to whichever screen is in front. */
export type Handler = (a: Action, from: Family) => void;
export type HandlerRef = React.MutableRefObject<Handler>;
export type Hint = { action: Action; label: string; run?: () => void };
