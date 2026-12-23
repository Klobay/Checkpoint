import { describe, expect, it } from 'vitest';
import { coalesce } from './coalesce';

/** A job whose runs are ended by hand. */
function job() {
  const ends: (() => void)[] = [];
  let runs = 0;
  const run = () => {
    runs++;
    return new Promise<void>((resolve) => ends.push(resolve));
  };
  const settle = async () => {
    ends.shift()?.();
    await new Promise((r) => setTimeout(r));
  };
  return { run, settle, runs: () => runs };
}

describe('coalesce', () => {
  it('answers a burst of calls with one more run', async () => {
    const j = job();
    const load = coalesce(j.run);
    load();
    load();
    load();
    expect(j.runs()).toBe(1);
    await j.settle();
    expect(j.runs()).toBe(2);
    await j.settle();
    expect(j.runs()).toBe(2);
  });

  it('is done for a caller only once a run that began after the call ended', async () => {
    const j = job();
    const load = coalesce(j.run);
    load();
    let done = false;
    load().then(() => (done = true));
    await j.settle();
    expect(done).toBe(false);
    await j.settle();
    expect(done).toBe(true);
  });

  it('runs again later', async () => {
    const j = job();
    const load = coalesce(j.run);
    const first = load();
    await j.settle();
    await first;
    load();
    expect(j.runs()).toBe(2);
  });
});
