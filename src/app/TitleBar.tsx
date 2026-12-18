import { Minus, Square, X } from 'lucide-react';
import { useApp } from './store';

/** Frameless window chrome: drag region + Windows caption buttons. */
export function TitleBar() {
  const { api } = useApp();
  return (
    <div className="titlebar" data-tauri-drag-region onDoubleClick={() => api.window.toggleMaximize()}>
      <div className="titlebar-caption">
        <button className="caption-btn" onClick={() => api.window.minimize()} aria-label="Minimize" tabIndex={-1}>
          <Minus size={14} strokeWidth={1.6} />
        </button>
        <button className="caption-btn" onClick={() => api.window.toggleMaximize()} aria-label="Maximize" tabIndex={-1}>
          <Square size={11} strokeWidth={1.6} />
        </button>
        <button className="caption-btn caption-close" onClick={() => api.window.close()} aria-label="Close" tabIndex={-1}>
          <X size={15} strokeWidth={1.6} />
        </button>
      </div>
    </div>
  );
}
