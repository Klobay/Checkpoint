import { describe, expect, it } from 'vitest';
import { menuAtPointer, menuOrigin } from './menu';

const rect = (left: number, top: number, width: number, height: number) => ({ left, top, width, height, right: left + width, bottom: top + height });

describe('menuOrigin', () => {
  it('grows a left-anchored menu from the middle of its trigger', () => {
    // CSS position values. Trigger 100..200 wide, menu starts at x=100, 8px below the trigger.
    expect(menuOrigin(rect(100, 20, 100, 30), { left: 100, top: 58 })).toBe('50px -8px');
  });
  it('measures from the right edge for a right-anchored menu', () => {
    // Bell at x 1100..1132 in a 1200px window; menu's right edge 12px from the window's.
    expect(menuOrigin(rect(1100, 4, 32, 32), { right: 12, top: 44 }, 1200)).toBe('calc(100% - 72px) -8px');
  });
  it('grows upward from the trigger when the menu opens above it', () => {
    expect(menuOrigin(rect(100, 500, 100, 30), { left: 100, bottom: 308 }, 1200, 800)).toBe('50px calc(100% + 8px)');
  });
});

describe('menuAtPointer', () => {
  it('opens down and to the right of the pointer', () => {
    expect(menuAtPointer(100, 200, 220, 80, 1400, 900)).toEqual({ left: 100, top: 200, origin: '0px 0px' });
  });
  it('flips left and up near the window edges, growing from the pointer', () => {
    expect(menuAtPointer(1350, 880, 220, 80, 1400, 900)).toEqual({ left: 1130, top: 800, origin: '220px 80px' });
  });
  it('stays inside a window smaller than the menu', () => {
    expect(menuAtPointer(10, 10, 220, 80, 100, 50)).toEqual({ left: 8, top: 8, origin: '2px 2px' });
  });
});
