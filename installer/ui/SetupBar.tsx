import { Minus, X } from 'lucide-react';
import logo from '../../src/assets/logo.svg';

interface Props {
  /** Closing now would stop halfway. */
  busy: boolean;
  busyTitle: string;
  minimize(): void;
  close(): void;
}

/** The title bar of the setup and uninstall windows. */
export function SetupBar({ busy, busyTitle, minimize, close }: Props) {
  return (
    <header className="setup-bar" data-tauri-drag-region>
      <div className="setup-brand" data-tauri-drag-region>
        <img src={logo} alt="" width={18} height={18} draggable={false} />
        <span className="wordmark">CHECKPOINT</span>
      </div>
      <div className="titlebar-caption">
        <button className="caption-btn" onClick={minimize} aria-label="Minimize" tabIndex={-1}>
          <Minus size={14} strokeWidth={1.6} />
        </button>
        <button className="caption-btn caption-close" onClick={close} aria-label="Close" tabIndex={-1} disabled={busy} title={busy ? busyTitle : undefined}>
          <X size={15} strokeWidth={1.6} />
        </button>
      </div>
    </header>
  );
}
