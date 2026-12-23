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

  it('uses soft tones only, and never many at full strength at once', () => {
    for (const s of SOUND_NAMES) {
      for (const n of SOUNDS[s]) expect(['sine', 'triangle']).toContain(n.type);
      for (const at of SOUNDS[s]) {
        const together = SOUNDS[s].filter((n) => n.at <= at.at && n.at + n.length > at.at).reduce((sum, n) => sum + n.gain, 0);
        expect(together).toBeLessThanOrEqual(1.6);
      }
    }
  });

  it('drops a sound when audio wakes up too late for it', async () => {
    vi.resetModules();
    const played = vi.fn();
    let wake = () => {};
    const node = () => ({ connect: (to: unknown) => to, disconnect() {}, start: played, stop() {}, gain: param(), frequency: param(), type: '' });
    const param = () => ({ value: 0, setValueAtTime() {}, exponentialRampToValueAtTime() {} });
    class Ctx {
      state = 'suspended';
      currentTime = 0;
      destination = {};
      createGain = node;
      createOscillator = node;
      resume = () => new Promise<void>((r) => (wake = r));
    }
    vi.stubGlobal('AudioContext', Ctx);
    const now = vi.spyOn(performance, 'now').mockReturnValue(0);
    const fresh = await import('./sounds');
    fresh.playSound('select', { enabled: true, volume: 70 });
    now.mockReturnValue(2000);
    wake();
    await Promise.resolve();
    expect(played).not.toHaveBeenCalled();
    now.mockReturnValue(3000);
    fresh.playSound('select', { enabled: true, volume: 70 });
    now.mockReturnValue(3020);
    wake();
    await Promise.resolve();
    expect(played).toHaveBeenCalled();
    now.mockRestore();
    vi.unstubAllGlobals();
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
