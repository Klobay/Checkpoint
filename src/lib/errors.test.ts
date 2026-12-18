import { describe, expect, it } from 'vitest';
import { explainError } from './errors';

describe('explainError', () => {
  it('splits an explained backend error', () => {
    const r = explainError("The drive is full. Free some space, then try again. Details: No space left on device (os error 28)");
    expect(r.message).toBe('The drive is full. Free some space, then try again.');
    expect(r.details).toBe('No space left on device (os error 28)');
  });

  it('explains raw Windows errors', () => {
    expect(explainError(new Error('Access is denied. (os error 5)')).message).toMatch(/^Windows didn't allow Checkpoint to change a file\. Close the game/);
    expect(explainError('The process cannot access the file because it is being used by another process. (os error 32)').message).toMatch(/^Another program has the file open/);
    expect(explainError('There is not enough space on the disk. (os error 112)').message).toMatch(/^The drive is full\./);
    expect(explainError('The system cannot find the path specified. (os error 3)').message).toMatch(/^A file or folder Checkpoint needs isn't there anymore\./);
  });

  it('explains network failures', () => {
    const r = explainError(new TypeError('Failed to fetch'));
    expect(r.message).toMatch(/internet connection/);
    expect(r.details).toBe('Failed to fetch');
  });

  it('keeps plain messages and drops the Error prefix', () => {
    expect(explainError(new Error('Give the save a name.'))).toEqual({ message: 'Give the save a name.' });
    expect(explainError('Error: Hades is running (Hades.exe). Close the game, then switch.').message).toBe('Hades is running (Hades.exe). Close the game, then switch.');
  });

  it('gives a next step for unknown technical errors', () => {
    const r = explainError({ weird: true });
    expect(r.message).toMatch(/Try again/);
  });
});
