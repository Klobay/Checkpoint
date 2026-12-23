export type Direction = 'left' | 'right' | 'up' | 'down';

export interface Box {
  left: number;
  top: number;
  width: number;
  height: number;
}

const center = (b: Box) => ({ x: b.left + b.width / 2, y: b.top + b.height / 2 });

/** The box to go to from `from` in a direction: near, and rather straight ahead than aside. −1: none. */
export function nearest(from: Box, boxes: Box[], dir: Direction): number {
  const c = center(from);
  let best = -1;
  let bestScore = Infinity;
  boxes.forEach((b, i) => {
    if (b === from) return;
    const p = center(b);
    const dx = p.x - c.x;
    const dy = p.y - c.y;
    const along = dir === 'left' ? -dx : dir === 'right' ? dx : dir === 'up' ? -dy : dy;
    const across = dir === 'left' || dir === 'right' ? Math.abs(dy) : Math.abs(dx);
    const overlaps =
      dir === 'left' || dir === 'right'
        ? b.top < from.top + from.height && from.top < b.top + b.height
        : b.left < from.left + from.width && from.left < b.left + b.width;
    if (along <= 1) return;
    const score = along + across * (overlaps ? 0.5 : 3);
    if (score < bestScore) {
      bestScore = score;
      best = i;
    }
  });
  return best;
}

const rect = (el: HTMLElement): Box => {
  const r = el.getBoundingClientRect();
  return { left: r.left, top: r.top, width: r.width, height: r.height };
};

const visible = (el: HTMLElement) => {
  const r = el.getBoundingClientRect();
  return r.width > 0 && r.height > 0;
};

const focusAndShow = (el: HTMLElement) => {
  el.focus();
  el.scrollIntoView?.({ block: 'nearest', inline: 'nearest' });
};

/** Move focus to the item nearest in a direction; null when there is none. `go` focuses it. */
export function moveFocus(items: HTMLElement[], dir: Direction, go: (el: HTMLElement) => void = focusAndShow): HTMLElement | null {
  const shown = items.filter(visible);
  if (!shown.length) return null;
  const current = shown.indexOf(document.activeElement as HTMLElement);
  if (current < 0) {
    go(shown[0]);
    return shown[0];
  }
  const boxes = shown.map(rect);
  const next = nearest(boxes[current], boxes, dir);
  if (next < 0) return null;
  go(shown[next]);
  return shown[next];
}
