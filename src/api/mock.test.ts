import { describe, expect, it } from 'vitest';
import { createMockApi } from './mock';

describe('mock api', () => {
  it('backupGame returns null for an unchanged game', async () => {
    const api = createMockApi();
    const lib = await api.getLibrary();
    const game = lib.games.find((g) => g.status === 'protected')!;
    expect(await api.backupGame(game.key)).toBeNull();
  });
});
