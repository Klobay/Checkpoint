import { describe, expect, it } from 'vitest';
import { padComboLabel, shortcutFromEvent } from './overlaySettings';

const ev = (key: string, code: string, mods: Partial<Record<'ctrlKey' | 'altKey' | 'shiftKey' | 'metaKey', boolean>> = {}) => ({
  key,
  code,
  ctrlKey: false,
  altKey: false,
  shiftKey: false,
  metaKey: false,
  ...mods,
});

describe('shortcutFromEvent', () => {
  it('writes shortcuts the way the app reads them', () => {
    expect(shortcutFromEvent(ev('F1', 'F1', { shiftKey: true }))).toBe('Shift+F1');
    expect(shortcutFromEvent(ev('o', 'KeyO', { ctrlKey: true, altKey: true }))).toBe('Ctrl+Alt+O');
    expect(shortcutFromEvent(ev('Tab', 'Tab', { shiftKey: true }))).toBe('Shift+Tab');
    expect(shortcutFromEvent(ev('F12', 'F12'))).toBe('F12');
    expect(shortcutFromEvent(ev('!', 'Digit1', { shiftKey: true }))).toBe('Shift+1');
  });

  it('refuses keys that would catch normal typing', () => {
    expect(shortcutFromEvent(ev('o', 'KeyO'))).toBeNull();
    expect(shortcutFromEvent(ev('Shift', 'ShiftLeft', { shiftKey: true }))).toBeNull();
    expect(shortcutFromEvent(ev('Enter', 'Enter', { ctrlKey: true }))).toBeNull();
  });
});

describe('padComboLabel', () => {
  it('names each choice', () => {
    expect(padComboLabel('view+menu')).toBe('View + Menu (Create + Options)');
    expect(padComboLabel('off')).toBe('Off');
  });
});
