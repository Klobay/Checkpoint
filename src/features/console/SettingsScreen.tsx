import { useEffect, useState, type ReactNode } from 'react';
import { useApp } from '../../app/store';
import { PAD_COMBOS, padComboLabel } from '../../lib/overlaySettings';
import { useUpdates } from '../updates/useUpdates';
import { showWhatsNew } from '../whatsNew/WhatsNew';
import { Hints } from './Hints';
import { useConsole } from './consoleContext';
import type { Action } from './navigation';
import { playSound } from './sounds';
import { useButtons } from './useButtons';

type Flag = 'consoleSounds' | 'consoleVibration' | 'consoleClock' | 'consoleDim' | 'startConsole' | 'overlayEnabled' | 'pauseGames';

interface Row {
  id: string;
  label: string;
  desc?: string;
  /** What stands on the right. */
  value?: ReactNode;
  /** A pressed it. */
  press?(): void;
  /** Left (−1) or right (1), for a choice or a level. */
  shift?(delta: 1 | -1): void;
  /** Has no effect now, because another setting is off. */
  muted?: boolean;
}

/** Console mode's own settings, read from a sofa. */
export function SettingsScreen() {
  const { api, update } = useApp();
  const { fx, settings: s, saveSettings, back, openMenu } = useConsole();
  const updates = useUpdates();
  const [version, setVersion] = useState('');
  useEffect(() => {
    api.appInfo().then(
      (i) => setVersion(i.version),
      () => {},
    );
  }, [api]);

  const flag = (id: Flag, label: string, desc?: string): Row => ({
    id,
    label,
    desc,
    value: (
      <span className={`console-switch${s?.[id] ? ' is-on' : ''}`} role="switch" aria-checked={!!s?.[id]} aria-label={label}>
        <i />
      </span>
    ),
    press: () => {
      if (!s) return;
      fx('toggle');
      saveSettings({ ...s, [id]: !s[id] });
    },
  });
  const volume = (delta: 1 | -1) => {
    if (!s) return;
    const v = Math.max(0, Math.min(100, s.consoleVolume + delta * 10));
    if (v === s.consoleVolume) return fx('edge');
    saveSettings({ ...s, consoleVolume: v });
    // Heard at the new volume.
    playSound('toggle', { enabled: s.consoleSounds, volume: v });
  };
  const combo = (delta: 1 | -1) => {
    if (!s) return;
    fx('toggle');
    saveSettings({ ...s, overlayPad: PAD_COMBOS[(PAD_COMBOS.indexOf(s.overlayPad) + delta + PAD_COMBOS.length) % PAD_COMBOS.length] });
  };

  const sections: { title: string; rows: Row[] }[] = [
    {
      title: 'Sound and vibration',
      rows: [
        flag('consoleSounds', 'Sound effects'),
        {
          id: 'volume',
          label: 'Volume',
          muted: s?.consoleSounds === false,
          value: (
            <span className="console-level" aria-label={`${s?.consoleVolume ?? 0}%`}>
              <i style={{ '--part': (s?.consoleVolume ?? 0) / 100 } as React.CSSProperties} />
            </span>
          ),
          shift: volume,
        },
        flag('consoleVibration', 'Controller vibration', 'When your controller and Windows support it.'),
      ],
    },
    {
      title: 'Screen',
      rows: [
        flag('consoleClock', 'Show the clock'),
        flag('consoleDim', 'Dim the screen when idle', 'After 5 minutes without a press. Any button brings it back.'),
        flag('startConsole', 'Start in console mode', 'Checkpoint opens full screen, ready for a controller.'),
      ],
    },
    {
      title: 'Overlay',
      rows: [
        flag('overlayEnabled', 'Overlay', 'Opens over your games with a shortcut or controller buttons.'),
        {
          id: 'combo',
          label: 'Overlay buttons',
          desc: 'Hold these together to open the overlay.',
          muted: s?.overlayEnabled === false,
          value: <span className="console-choice">{s ? padComboLabel(s.overlayPad) : ''}</span>,
          press: () => combo(1),
          shift: combo,
        },
        flag('pauseGames', 'Pause the game', "Freezes your game while the overlay or console mode is open, so it doesn't react to the controller."),
      ],
    },
    {
      title: 'About',
      rows: [
        { id: 'about', label: 'About this update', value: version && `Version ${version}`, press: () => (fx('select'), showWhatsNew()) },
        update && !update.portable
          ? {
              id: 'update',
              label: `Install version ${update.version}`,
              desc: 'Checkpoint restarts by itself.',
              value: updates.installing ? 'Installing' : undefined,
              press: () => {
                if (updates.installing) return;
                fx('select');
                updates.install().then((ok) => !ok && fx('error'));
              },
            }
          : {
              id: 'update',
              label: 'Check for updates',
              desc: update ? `Version ${update.version} is out. Download it from the desktop.` : undefined,
              value: updates.checking ? 'Checking' : undefined,
              press: () => {
                if (updates.checking) return;
                fx('select');
                updates.check().then((ok) => fx(ok ? 'toggle' : 'error'));
              },
            },
      ],
    },
  ];
  const rows = sections.flatMap((x) => x.rows);

  const [at, setAt] = useState('');
  const current = rows.find((r) => r.id === at);
  const nav = useButtons<HTMLElement>({
    name: 'settings',
    on: { b: back, menu: openMenu },
    before: (a: Action) => {
      if ((a !== 'left' && a !== 'right') || !current?.shift) return false;
      current.shift(a === 'left' ? -1 : 1);
      return true;
    },
  });

  return (
    <>
      <section
        className="console-scroll console-page is-narrow"
        data-scroll
        {...nav}
        onFocus={(e) => {
          nav.onFocus(e);
          setAt((e.target as HTMLElement).dataset.id ?? '');
        }}
      >
        <h1 className="console-page-title">Settings</h1>
        {sections.map((x) => (
          <div key={x.title} className="console-list">
            <h2 className="console-heading">{x.title}</h2>
            {x.rows.map((r) => (
              <button
                key={r.id}
                className={`console-item${r.muted ? ' is-muted' : ''}`}
                data-nav
                data-id={r.id}
                tabIndex={-1}
                onClick={(e) => {
                  if (r.press) r.press();
                  // The mouse sets the level by which half of the bar it presses.
                  else if (e.detail > 0) {
                    const bar = e.currentTarget.lastElementChild!.getBoundingClientRect();
                    r.shift?.(e.clientX < bar.left + bar.width / 2 ? -1 : 1);
                  }
                }}
              >
                <span className="console-item-text">
                  {r.label}
                  {r.desc && <small>{r.desc}</small>}
                </span>
                {r.value && (typeof r.value === 'string' ? <span className="console-item-value">{r.value}</span> : r.value)}
              </button>
            ))}
          </div>
        ))}
      </section>
      <Hints
        hints={[
          current?.shift ? { action: ['left', 'right'], label: 'Change' } : { action: 'a', label: 'Select' },
          { action: 'b', label: 'Back', run: back },
          { action: 'menu', label: 'Menu', run: openMenu },
        ]}
      />
    </>
  );
}
