import { describe, expect, it } from 'vitest';
import { ROWS, startsName, typeKey } from './typing';

describe('the on-screen keyboard', () => {
  it('has every letter and digit once', () => {
    const all = ROWS.flat().join('');
    for (const c of 'abcdefghijklmnopqrstuvwxyz0123456789') expect(all.split(c)).toHaveLength(2);
  });
  it('has rows of the same length, so moving up and down stays in a column', () => {
    expect(new Set(ROWS.map((r) => r.length)).size).toBe(1);
  });

  it('adds what is pressed, up to the limit', () => {
    expect(typeKey('ab', 'c', 60)).toBe('abc');
    expect(typeKey('ab', 'c', 2)).toBe('ab');
    expect(typeKey('ab', 'space', 60)).toBe('ab ');
  });
  it('never starts with a space or puts two in a row', () => {
    expect(typeKey('', 'space', 60)).toBe('');
    expect(typeKey('ab ', 'space', 60)).toBe('ab ');
  });
  it('deletes one character, whole emoji included', () => {
    expect(typeKey('abc', 'delete', 60)).toBe('ab');
    expect(typeKey('', 'delete', 60)).toBe('');
    expect(typeKey('a🎮', 'delete', 60)).toBe('a');
  });

  it('knows where a name starts, for the capital letter', () => {
    expect(startsName('')).toBe(true);
    expect(startsName('Mid')).toBe(false);
    expect(startsName('Mid ')).toBe(false);
  });
});
