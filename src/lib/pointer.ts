const MOVE = 6;
let hidden = false;
let installed = false;
let origin: { x: number; y: number } | null = null;

const root = () => document.documentElement;

export function pointerHidden() {
  return hidden;
}

export function hidePointer() {
  if (hidden) return;
  hidden = true;
  origin = null;
  root().dataset.pointer = 'hidden';
}

export function showPointer() {
  if (!hidden) return;
  hidden = false;
  origin = null;
  delete root().dataset.pointer;
}

export function installPointerWatch() {
  if (installed) return;
  installed = true;
  window.addEventListener(
    'pointermove',
    (e) => {
      if (!hidden || e.pointerType !== 'mouse') return;
      if (!origin) {
        origin = { x: e.screenX, y: e.screenY };
        return;
      }
      if (Math.abs(e.screenX - origin.x) + Math.abs(e.screenY - origin.y) >= MOVE) showPointer();
    },
    true,
  );
  window.addEventListener('pointerdown', () => showPointer(), true);
}
