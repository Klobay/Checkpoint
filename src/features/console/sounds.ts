/**
 * Console mode's sound effects, made here with Web Audio: no sound files. One palette, so
 * they belong together: soft sines and triangles around D major, short, with quick decays.
 * Moving is a tick, picking rises, going back falls, Play is a bright chord.
 */

export type Sound = 'open' | 'close' | 'move' | 'edge' | 'tab' | 'select' | 'back' | 'menuOpen' | 'menuClose' | 'play' | 'stop' | 'switch' | 'toggle' | 'error';

export interface Note {
  /** Hz. */
  freq: number;
  /** Seconds after the sound starts. */
  at: number;
  /** Seconds, attack to silence. */
  length: number;
  type: OscillatorType;
  /** 0–1, before the volume setting. */
  gain: number;
  /** Glide to this pitch over the note. */
  slideTo?: number;
}

const n = (freq: number, at: number, length: number, type: OscillatorType, gain: number, slideTo?: number): Note => ({ freq, at, length, type, gain, slideTo });

// D major, for the musical sounds.
const D3 = 146.83,
  B3 = 246.94,
  D4 = 293.66,
  Fs4 = 369.99,
  G4 = 392.0,
  A4 = 440.0,
  B4 = 493.88,
  D5 = 587.33,
  E5 = 659.25,
  Fs5 = 739.99,
  A5 = 880.0,
  D6 = 1174.66;

export const SOUNDS: Record<Sound, Note[]> = {
  // Console mode opens: a rising arpeggio with a shimmer on top.
  open: [
    n(D4, 0, 0.3, 'triangle', 0.38),
    n(Fs4, 0.07, 0.3, 'triangle', 0.34),
    n(A4, 0.14, 0.32, 'triangle', 0.34),
    n(D5, 0.21, 0.45, 'triangle', 0.38),
    n(D6, 0.21, 0.45, 'sine', 0.08),
  ],
  // And closes: the same notes, falling, softer.
  close: [n(D5, 0, 0.26, 'triangle', 0.4), n(A4, 0.07, 0.26, 'triangle', 0.38), n(Fs4, 0.14, 0.26, 'triangle', 0.36), n(D4, 0.21, 0.4, 'triangle', 0.4)],
  // Moving from one game to the next: a short, high tick.
  move: [n(1180, 0, 0.04, 'sine', 0.2)],
  // Nowhere further to go: a dull bump.
  edge: [n(120, 0, 0.1, 'sine', 0.5, 80)],
  // Another tab: a quick upward swish.
  tab: [n(620, 0, 0.08, 'triangle', 0.25, 880)],
  // Opening a game: a round pop, rising.
  select: [n(B4, 0, 0.09, 'sine', 0.55, E5 * 1.2), n(E5 * 2, 0.02, 0.07, 'sine', 0.12)],
  // Going back: the pop, falling.
  back: [n(E5, 0, 0.09, 'sine', 0.5, B4 * 0.8)],
  // The menu slides up: two notes, rising.
  menuOpen: [n(A4, 0, 0.12, 'sine', 0.45), n(E5, 0.06, 0.16, 'sine', 0.45)],
  // And down.
  menuClose: [n(E5, 0, 0.1, 'sine', 0.4), n(A4, 0.05, 0.14, 'sine', 0.4)],
  // Play: a low thump and a bright chord that rings.
  play: [
    n(D3, 0, 0.25, 'sine', 0.5, D3 * 0.8),
    n(D5, 0.04, 0.6, 'triangle', 0.32),
    n(Fs5, 0.08, 0.58, 'triangle', 0.28),
    n(A5, 0.12, 0.56, 'triangle', 0.28),
    n(D6, 0.16, 0.5, 'sine', 0.1),
  ],
  // Stop: falling thirds, short.
  stop: [n(A4, 0, 0.14, 'triangle', 0.45), n(Fs4, 0.09, 0.14, 'triangle', 0.45), n(D4, 0.18, 0.28, 'triangle', 0.5)],
  // Now playing another save: two clear tones and a sparkle.
  switch: [n(G4, 0, 0.16, 'sine', 0.5), n(D5, 0.1, 0.3, 'sine', 0.5), n(A5 * 2, 0.16, 0.2, 'sine', 0.08), n(Fs5 * 2, 0.22, 0.18, 'sine', 0.06)],
  // A setting changes: a tiny click.
  toggle: [n(D5, 0, 0.04, 'sine', 0.3), n(A5, 0.025, 0.05, 'sine', 0.22)],
  // Something didn't work: two low notes, falling.
  error: [n(D4, 0, 0.12, 'triangle', 0.4), n(B3, 0.11, 0.2, 'triangle', 0.4)],
};

export const SOUND_NAMES = Object.keys(SOUNDS) as Sound[];

/** Loudness for the volume setting (0–100): curved like hearing, at most half of full scale. */
export function gainFor(volume: number): number {
  const v = Math.max(0, Math.min(100, volume)) / 100;
  return 0.5 * v * v;
}

let audio: AudioContext | null = null;

/** A sound this late (ms) belongs to a moment that is over: it is dropped. */
const TOO_LATE = 150;

/** Play a sound now, at the user's volume. Does nothing (and opens no audio) when sounds are off. */
export function playSound(sound: Sound, opts: { enabled: boolean; volume: number }) {
  const level = gainFor(opts.volume);
  if (!opts.enabled || level <= 0 || typeof AudioContext === 'undefined') return;
  try {
    const ctx = (audio ??= new AudioContext());
    if (ctx.state !== 'suspended') return schedule(ctx, sound, level);
    // The browser may keep audio asleep until the first press.
    const asked = performance.now();
    ctx.resume().then(
      () => performance.now() - asked < TOO_LATE && schedule(ctx, sound, level),
      () => {},
    );
  } catch {
    // No audio device: stay quiet.
  }
}

function schedule(ctx: AudioContext, sound: Sound, level: number) {
  try {
    const out = ctx.createGain();
    out.gain.value = level;
    out.connect(ctx.destination);
    const start = ctx.currentTime + 0.005;
    let end = start;
    for (const note of SOUNDS[sound]) {
      const t = start + note.at;
      const osc = ctx.createOscillator();
      const env = ctx.createGain();
      osc.type = note.type;
      osc.frequency.setValueAtTime(note.freq, t);
      if (note.slideTo) osc.frequency.exponentialRampToValueAtTime(note.slideTo, t + note.length);
      env.gain.setValueAtTime(0.0001, t);
      env.gain.exponentialRampToValueAtTime(note.gain, t + 0.006);
      env.gain.exponentialRampToValueAtTime(0.0001, t + note.length);
      osc.connect(env).connect(out);
      osc.start(t);
      osc.stop(t + note.length + 0.02);
      end = Math.max(end, t + note.length + 0.05);
    }
    window.setTimeout(() => out.disconnect(), (end - ctx.currentTime) * 1000 + 50);
  } catch {
    // No audio device: stay quiet.
  }
}

export type Rumble = { duration: number; strong: number; weak: number };

/** Controller vibration for the moments that deserve one. */
export const RUMBLE: Partial<Record<Sound, Rumble>> = {
  select: { duration: 40, strong: 0, weak: 0.35 },
  edge: { duration: 60, strong: 0.25, weak: 0 },
  play: { duration: 220, strong: 0.6, weak: 0.4 },
  stop: { duration: 160, strong: 0.5, weak: 0.2 },
  switch: { duration: 120, strong: 0.3, weak: 0.5 },
  error: { duration: 140, strong: 0.7, weak: 0 },
};

type Actuator = { playEffect?(type: string, params: { duration: number; strongMagnitude: number; weakMagnitude: number }): Promise<unknown> };

/** Vibrate the connected controller, where Windows and the controller support it. */
export function rumble(sound: Sound) {
  const r = RUMBLE[sound];
  if (!r) return;
  const pad = [...(navigator.getGamepads?.() ?? [])].find((p) => p?.connected);
  const actuator = (pad as (Gamepad & { vibrationActuator?: Actuator }) | undefined)?.vibrationActuator;
  actuator?.playEffect?.('dual-rumble', { duration: r.duration, strongMagnitude: r.strong, weakMagnitude: r.weak })?.catch(() => {});
}
