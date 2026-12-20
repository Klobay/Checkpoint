import { describe, expect, it, vi } from 'vitest';
import { gainFor, playSound, RUMBLE, SOUND_NAMES, SOUNDS } from './sounds';

describe('console sounds', () => {
  it('has notes for every sound, each its own', () => {
    const patterns = SOUND_NAMES.map((s) => JSON.stringify(SOUNDS[s]));
    for (const s of SOUND_NAMES) expect(SOUNDS[s].length).toBeGreaterThan(0);
    expect(new Set(patterns).size).toBe(SOUND_NAMES.length);
  });

  it('keeps every note short and audible', () => {
    for (const s of SOUND_NAMES)
      for (const n of SOUNDS[s]) {
        expect(n.freq).toBeGreaterThan(40);
        expect(n.freq).toBeLessThan(5000);
        expect(n.at + n.length).toBeLessThanOrEqual(0.7);
      }
  });

  it('turns the volume into a gentle level: silent at 0, louder as it rises, never harsh', () => {
    expect(gainFor(0)).toBe(0);
    expect(gainFor(-5)).toBe(0);
    let last = 0;
    for (const v of [10, 30, 50, 70, 100]) {
      expect(gainFor(v)).toBeGreaterThan(last);
      last = gainFor(v);
    }
    expect(gainFor(100)).toBeLessThanOrEqual(0.5);
    expect(gainFor(250)).toBe(gainFor(100));
  });

  it('makes no sound, and opens no audio, when sounds are off or silent', () => {
    const ctx = vi.fn();
    vi.stubGlobal('AudioContext', ctx);
    playSound('select', { enabled: false, volume: 70 });
    playSound('select', { enabled: true, volume: 0 });
    expect(ctx).not.toHaveBeenCalled();
    vi.unstubAllGlobals();
  });

  it('rumbles for big moments only, never for moving around', () => {
    expect(RUMBLE.move).toBeUndefined();
    expect(RUMBLE.tab).toBeUndefined();
    expect(RUMBLE.play).toBeDefined();
    expect(RUMBLE.switch).toBeDefined();
  });
});
