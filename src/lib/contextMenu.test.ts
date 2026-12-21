import { describe, expect, it } from 'vitest';
import { allowContextMenu } from './contextMenu';

const el = (html: string) => {
  const host = document.createElement('div');
  host.innerHTML = html;
  return host.firstElementChild!;
};

describe('allowContextMenu', () => {
  it('blocks plain UI', () => {
    expect(allowContextMenu(el('<button>Back up</button>'))).toBe(false);
    expect(allowContextMenu(el('<div><span>Library</span></div>').firstElementChild)).toBe(false);
    expect(allowContextMenu(null)).toBe(false);
  });

  it('allows text fields for copy and paste', () => {
    expect(allowContextMenu(el('<input type="text" />'))).toBe(true);
    expect(allowContextMenu(el('<input />'))).toBe(true);
    expect(allowContextMenu(el('<textarea></textarea>'))).toBe(true);
    expect(allowContextMenu(el('<div contenteditable="true"></div>'))).toBe(true);
  });

  it('blocks toggles that are inputs', () => {
    expect(allowContextMenu(el('<input type="checkbox" />'))).toBe(false);
  });

  it('allows selectable text only with a selection', () => {
    const path = el('<p class="selectable"><span>C:\\Saves</span></p>').firstElementChild;
    expect(allowContextMenu(path, '')).toBe(false);
    expect(allowContextMenu(path, 'C:\\Saves')).toBe(true);
  });

  it('respects an opt-out', () => {
    expect(allowContextMenu(el('<div data-no-context-menu><input /></div>').firstElementChild)).toBe(false);
  });
});
