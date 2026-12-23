import type { ReactNode } from 'react';
import type { Settings } from '../../api';

/** What every group of settings gets: the settings, and how to change them. */
export interface SettingsProps {
  s: Settings;
  /** Saves the settings; shows `message` when it worked. */
  save(next: Settings, message?: string): Promise<void>;
  /** Shows settings that a command of its own has already saved. */
  setS(next: Settings): void;
}

export function Section({ title, desc, children }: { title: string; desc?: string; children: ReactNode }) {
  return (
    <section className="settings-section">
      <div className="settings-intro">
        <h2>{title}</h2>
        {desc && <p>{desc}</p>}
      </div>
      <div className="settings-body">{children}</div>
    </section>
  );
}
