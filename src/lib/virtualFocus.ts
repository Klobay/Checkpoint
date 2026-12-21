let marked: HTMLElement | null = null;

export function markFocused(el: HTMLElement | null) {
  if (marked === el) return;
  marked?.removeAttribute('data-focused');
  marked = el;
  el?.setAttribute('data-focused', '');
}

export function trackFocus() {
  const native = HTMLElement.prototype.focus;
  HTMLElement.prototype.focus = function focus(this: HTMLElement, options?: FocusOptions) {
    native.call(this, options);
    markFocused(this);
  };
  document.addEventListener('focusin', (e) => markFocused(e.target instanceof HTMLElement ? e.target : null));
}
