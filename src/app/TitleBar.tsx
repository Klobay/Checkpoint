import { Gamepad2, Minus, Square, X } from 'lucide-react';
import { useApp } from './store';
import { Bell } from '../features/notifications/Bell';

/** Frameless window chrome: an empty drag area with console mode, the bell and the window buttons on the right. */
export function TitleBar() {
  const { api, setConsoleMode } = useApp();
  return (
    <div className="titlebar" data-tauri-drag-region onDoubleClick={(e) => e.target === e.currentTarget && api.window.toggleMaximize()}>
      <div className="titlebar-tools">
        <button className="icon-btn" onClick={() => setConsoleMode(true)} aria-label="Console mode" title="Console mode (F11)">
          <Gamepad2 size={18} strokeWidth={1.8} />
        </button>
        <Bell />
      </div>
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
