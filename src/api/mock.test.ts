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

describe('mock save folder suggestions', () => {
  // The mock keeps one library for the whole file, so the order matters.
  it('rejectSaveFolder removes only that suggestion', async () => {
    const api = createMockApi();
    const game = (await api.getLibrary()).games.find((g) => g.suggestions.length > 1)!;
    const [first, second] = game.suggestions;
    const after = (await api.rejectSaveFolder(game.key, first.path)).games.find((g) => g.key === game.key)!;
    expect(after.suggestions.map((s) => s.path)).toEqual([second.path]);
  });
  it('useSaveFolder turns a suggestion into a save folder', async () => {
    const api = createMockApi();
    const game = (await api.getLibrary()).games.find((g) => g.suggestions.length > 0)!;
    const path = game.suggestions[0].path;
    const after = (await api.useSaveFolder(game.key, path)).games.find((g) => g.key === game.key)!;
    expect(after.roots.map((r) => r.path)).toContain(path);
    expect(after.suggestions).toEqual([]);
  });
});
