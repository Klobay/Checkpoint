import { describe, expect, it } from 'vitest';
import { trackFocus } from './virtualFocus';

describe('trackFocus', () => {
  it('marks only the last focused element', () => {
    trackFocus();
    const a = document.createElement('button');
    const b = document.createElement('button');
    document.body.append(a, b);
    a.focus();
    expect(a.hasAttribute('data-focused')).toBe(true);
    b.focus();
    expect(a.hasAttribute('data-focused')).toBe(false);
    expect(b.hasAttribute('data-focused')).toBe(true);
    a.remove();
    b.remove();
  });
});
