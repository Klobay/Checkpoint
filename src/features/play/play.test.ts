import { describe, expect, it } from 'vitest';
import { canPlay, playLabel } from './play';

const game = (o: Partial<{ running: boolean; launch: 'url' | 'program' | null }>) => ({ running: false, launch: 'url' as const, ...o });

describe('playLabel', () => {
  it('says Play when idle', () => expect(playLabel(game({}), false)).toBe('Play'));
  it('says Starting… while waiting for the game', () => expect(playLabel(game({}), true)).toBe('Starting…'));
  it('says Stop while the game runs', () => expect(playLabel(game({ running: true }), true)).toBe('Stop'));
});

describe('canPlay', () => {
  it('needs a way to start the game', () => {
    expect(canPlay(game({ launch: null }))).toBe(false);
    expect(canPlay(game({ launch: 'program' }))).toBe(true);
  });
  it('can stop a running game Checkpoint cannot start', () => {
    expect(canPlay(game({ launch: null, running: true }))).toBe(true);
  });
});
