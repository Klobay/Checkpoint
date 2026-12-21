import { describe, expect, it } from 'vitest';
import { nearest, type Box } from './spatial';

const box = (left: number, top: number, width = 100, height = 40): Box => ({ left, top, width, height });

describe('nearest', () => {
  const stack = [box(0, 0), box(0, 50), box(0, 100)];

  it('moves down and up a vertical stack', () => {
    expect(nearest(stack[0], stack, 'down')).toBe(1);
    expect(nearest(stack[1], stack, 'down')).toBe(2);
    expect(nearest(stack[2], stack, 'up')).toBe(1);
  });

  it('stays put at the edges', () => {
    expect(nearest(stack[0], stack, 'up')).toBe(-1);
    expect(nearest(stack[2], stack, 'down')).toBe(-1);
    expect(nearest(stack[1], stack, 'left')).toBe(-1);
  });

  it('prefers the item in line over a closer one off to the side', () => {
    const boxes = [box(0, 0), box(140, 60), box(0, 120)];
    expect(nearest(boxes[0], boxes, 'down')).toBe(2);
  });

  it('moves along a row of buttons', () => {
    const row = [box(0, 0), box(110, 0), box(220, 0)];
    expect(nearest(row[0], row, 'right')).toBe(1);
    expect(nearest(row[2], row, 'left')).toBe(1);
    expect(nearest(row[1], row, 'down')).toBe(-1);
  });
});
