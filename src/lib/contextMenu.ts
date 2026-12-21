const EDITABLE = 'input:not([type="checkbox"]):not([type="radio"]):not([type="range"]):not([type="button"]), textarea, [contenteditable=""], [contenteditable="true"]';

export function allowContextMenu(target: EventTarget | null, selection: string = ''): boolean {
  if (!(target instanceof Element)) return false;
  if (target.closest('[data-no-context-menu]')) return false;
  if (target.closest(EDITABLE)) return true;
  return selection.trim().length > 0 && target.closest('.selectable') !== null;
}

export function blockContextMenu() {
  window.addEventListener('contextmenu', (e) => {
    if (!allowContextMenu(e.target, window.getSelection()?.toString() ?? '')) e.preventDefault();
  });
}
