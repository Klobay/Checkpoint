import { useEffect, useState } from 'react';
import { AnimatePresence, motion } from 'motion/react';
import { LogOut, Play, Settings2, type LucideIcon } from 'lucide-react';
import type { AppInfo, PadCombo, Settings } from '../../api';
import { PAD_COMBOS, padComboLabel } from '../../lib/overlaySettings';
import { useApp } from '../../app/store';
import { errorText } from '../../lib/errors';
import { dur, ease } from '../../lib/motion';
import { nextIndex, type Family } from './navigation';
import { Glyph } from './Glyph';
import { useConsole, type HandlerRef } from './consoleContext';
import { playSound } from './sounds';
import { showWhatsNew } from '../whatsNew/WhatsNew';

const fade = { duration: dur.slow, ease };

/** The Menu button's panel: resume, the console settings, or leave console mode. */
export function ConsoleMenu({ family, handler, close, exit }: { family: Family; handler: HandlerRef; close(): void; exit(): void }) {
  const { fx } = useConsole();
  const [page, setPage] = useState<'menu' | 'settings'>('menu');
  return (
    <motion.div
      className="console-menu-backdrop"
      initial={{ opacity: 0 }}
      animate={{ opacity: 1, transition: fade }}
      exit={{ opacity: 0, transition: fade }}
      onClick={close}
    >
      <motion.div
        className={`console-menu${page === 'settings' ? ' is-wide' : ''}`}
        layout
        transition={fade}
        initial={{ opacity: 0, scale: 0.96 }}
        animate={{ opacity: 1, scale: 1, transition: fade }}
        exit={{ opacity: 0, scale: 0.98, transition: { duration: dur.fast } }}
        onClick={(e) => e.stopPropagation()}
      >
        <AnimatePresence mode="wait" initial={false}>
          {page === 'menu' ? (
            <MenuList
              key="menu"
              family={family}
              handler={handler}
              close={close}
              exit={exit}
              openSettings={() => {
                fx('select');
                setPage('settings');
              }}
            />
          ) : (
            <SettingsPage
              key="settings"
              family={family}
              handler={handler}
              back={() => {
                fx('back');
                setPage('menu');
              }}
            />
          )}
        </AnimatePresence>
      </motion.div>
    </motion.div>
  );
}

function MenuList({ family, handler, close, exit, openSettings }: { family: Family; handler: HandlerRef; close(): void; exit(): void; openSettings(): void }) {
  const { fx } = useConsole();
  const items: { label: string; icon: LucideIcon; run(): void }[] = [
    { label: 'Resume', icon: Play, run: close },
    { label: 'Settings', icon: Settings2, run: openSettings },
    { label: 'Exit console mode', icon: LogOut, run: exit },
  ];
  const [focus, setFocus] = useState(0);
  handler.current = (a) => {
    if (a === 'up' || a === 'down') {
      const next = nextIndex(focus, a === 'up' ? -1 : 1, items.length);
      fx(next === focus ? 'edge' : 'move');
      setFocus(next);
    } else if (a === 'a') items[focus].run();
    else if (a === 'b' || a === 'menu') close();
  };
  return (
    <motion.div
      className="console-menu-page"
      initial={{ opacity: 0 }}
      animate={{ opacity: 1, transition: fade }}
      exit={{ opacity: 0, transition: { duration: dur.fast } }}
    >
      <div className="console-menu-list" role="menu" aria-orientation="vertical">
        {items.map((it, i) => (
          <button
            key={it.label}
            role="menuitem"
            className={`console-menu-item${i === focus ? ' is-focused' : ''}`}
            onMouseEnter={() => setFocus(i)}
            onClick={it.run}
            tabIndex={-1}
          >
            <it.icon size={22} strokeWidth={2} aria-hidden="true" />
            <span>{it.label}</span>
          </button>
        ))}
      </div>
      <div className="console-menu-hints">
        <span className="console-menu-hint">
          <Glyph action="a" family={family} /> Select
        </span>
        <span className="console-menu-hint">
          <Glyph action="b" family={family} /> Close
        </span>
      </div>
    </motion.div>
  );
}

type Row =
  | { kind: 'switch'; label: string; desc?: string; key: keyof Settings & ('consoleSounds' | 'consoleVibration' | 'consoleClock' | 'startConsole' | 'overlayEnabled' | 'overlayPause') }
  | { kind: 'volume'; label: string }
  | { kind: 'pad'; label: string; desc?: string }
  | { kind: 'info'; label: string; value: string }
  | { kind: 'button'; label: string; value?: string; run(): void; busy?: boolean };

/** Console settings, read from a sofa: one list, up and down to move, A to change, left and right for the volume. */
function SettingsPage({ family, handler, back }: { family: Family; handler: HandlerRef; back(): void }) {
  const { api, update, setUpdate } = useApp();
  const { fx, settings, saveSettings } = useConsole();
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [checking, setChecking] = useState(false);
  const [installing, setInstalling] = useState(false);
  const [note, setNote] = useState<string | null>(null);
  const [focus, setFocus] = useState(0);
  useEffect(() => {
    api.appInfo().then(setInfo);
  }, [api]);

  const check = async () => {
    setChecking(true);
    setNote(null);
    try {
      const u = await api.checkUpdate();
      setUpdate(u);
      setNote(u ? null : 'You have the latest version.');
      fx(u ? 'switch' : 'toggle');
    } catch (e) {
      setNote(`Couldn't check: ${errorText(e)}`);
      fx('error');
    } finally {
      setChecking(false);
    }
  };
  const install = async () => {
    setInstalling(true);
    try {
      await api.installUpdate();
    } catch (e) {
      setNote(`The update was not installed: ${errorText(e)}`);
      fx('error');
    } finally {
      setInstalling(false);
    }
  };

  const rows: Row[] = [
    { kind: 'switch', label: 'Sound effects', key: 'consoleSounds' },
    { kind: 'volume', label: 'Volume' },
    { kind: 'switch', label: 'Controller vibration', desc: 'When your controller and Windows support it.', key: 'consoleVibration' },
    { kind: 'switch', label: 'Show the clock', key: 'consoleClock' },
    { kind: 'switch', label: 'Start in console mode', desc: 'Checkpoint opens full screen, ready for a controller.', key: 'startConsole' },
    { kind: 'switch', label: 'Overlay', desc: 'Opens over your games with a shortcut or controller buttons.', key: 'overlayEnabled' },
    { kind: 'pad', label: 'Overlay buttons', desc: 'Hold these together to open the overlay.' },
    { kind: 'switch', label: 'Pause the game', desc: 'Freezes the game while the overlay is open. Leave off for online games.', key: 'overlayPause' },
    { kind: 'info', label: 'Version', value: info ? info.version : '…' },
    { kind: 'button', label: 'About this update', value: "What's new in this version", run: showWhatsNew },
    update
      ? update.portable
        ? { kind: 'info', label: `Version ${update.version} is ready`, value: 'Exit console mode to download it' }
        : { kind: 'button', label: `Install version ${update.version}`, value: installing ? 'Installing…' : undefined, run: install, busy: installing }
      : { kind: 'button', label: 'Check for updates', value: checking ? 'Checking…' : (note ?? undefined), run: check, busy: checking },
  ];
  // The version line can't be changed: focus skips it.
  const usable = rows.map((r, i) => (r.kind === 'info' ? -1 : i)).filter((i) => i >= 0);
  const at = usable.includes(focus) ? focus : usable[0];

  const flip = (key: Extract<Row, { kind: 'switch' }>['key']) => {
    if (!settings) return;
    saveSettings({ ...settings, [key]: !settings[key] });
    fx('toggle');
  };
  const volume = (delta: number) => {
    if (!settings) return;
    const v = Math.max(0, Math.min(100, settings.consoleVolume + delta));
    if (v === settings.consoleVolume) return fx('edge');
    const next = { ...settings, consoleVolume: v };
    saveSettings(next);
    // Heard at the new volume.
    playSound('toggle', { enabled: next.consoleSounds, volume: v });
  };
  const cyclePad = (delta: number) => {
    if (!settings) return;
    const i = PAD_COMBOS.indexOf(settings.overlayPad);
    const next: PadCombo = PAD_COMBOS[(i + delta + PAD_COMBOS.length) % PAD_COMBOS.length];
    saveSettings({ ...settings, overlayPad: next });
    fx('toggle');
  };
  const activate = (r: Row) => {
    if (r.kind === 'switch') flip(r.key);
    else if (r.kind === 'pad') cyclePad(1);
    else if (r.kind === 'button' && !r.busy) r.run();
  };

  handler.current = (a) => {
    const row = rows[at];
    if (a === 'up' || a === 'down') {
      const i = usable.indexOf(at);
      const next = usable[Math.max(0, Math.min(usable.length - 1, i + (a === 'up' ? -1 : 1)))];
      fx(next === at ? 'edge' : 'move');
      setFocus(next);
    } else if ((a === 'left' || a === 'right') && row.kind === 'volume') volume(a === 'left' ? -10 : 10);
    else if ((a === 'left' || a === 'right') && row.kind === 'pad') cyclePad(a === 'left' ? -1 : 1);
    else if (a === 'a') activate(row);
    else if (a === 'b') back();
  };

  return (
    <motion.div
      className="console-settings"
      initial={{ opacity: 0, x: 16 }}
      animate={{ opacity: 1, x: 0, transition: fade }}
      exit={{ opacity: 0, x: 16, transition: { duration: dur.fast } }}
    >
      <h2 className="console-settings-title">Settings</h2>
      <div className="console-settings-group">Console mode</div>
      {rows.map((r, i) => (
        <SettingRow key={r.label} row={r} index={i} focused={i === at} settings={settings} onHover={setFocus} onActivate={activate} onVolume={volume} />
      ))}
      <div className="console-menu-hints">
        <span className="console-menu-hint">
          {rows[at]?.kind === 'volume' || rows[at]?.kind === 'pad' ? (
            <>
              <Glyph action="left" family={family} />
              <Glyph action="right" family={family} />
            </>
          ) : (
            <Glyph action="a" family={family} />
          )}
          Change
        </span>
        <span className="console-menu-hint">
          <Glyph action="b" family={family} /> Back
        </span>
      </div>
    </motion.div>
  );
}

function SettingRow({
  row,
  index,
  focused,
  settings,
  onHover,
  onActivate,
  onVolume,
}: {
  row: Row;
  index: number;
  focused: boolean;
  settings: Settings | null;
  onHover(i: number): void;
  onActivate(r: Row): void;
  onVolume(delta: number): void;
}) {
  // "About" starts at the version line.
  const heading =
    row.kind === 'info' && row.label === 'Version' ? (
      <div className="console-settings-group">About</div>
    ) : row.kind === 'switch' && row.key === 'overlayEnabled' ? (
      <div className="console-settings-group">Overlay</div>
    ) : null;
  const muted = settings !== null && ((row.kind === 'volume' && !settings.consoleSounds) || ((row.kind === 'pad' || (row.kind === 'switch' && row.key === 'overlayPause')) && !settings.overlayEnabled));
  return (
    <>
      {heading}
      <div
        ref={(el) => {
          if (focused) el?.scrollIntoView({ block: 'nearest' });
        }}
        className={`console-setting${focused ? ' is-focused' : ''}${row.kind === 'info' ? ' is-info' : ''}${muted ? ' is-muted' : ''}`}
        onMouseEnter={() => row.kind !== 'info' && onHover(index)}
        onClick={() => onActivate(row)}
      >
        <span className="console-setting-text">
          <span className="console-setting-label">{row.label}</span>
          {(row.kind === 'switch' || row.kind === 'pad') && row.desc && <span className="console-setting-desc">{row.desc}</span>}
        </span>
        {row.kind === 'switch' && (
          <span className={`console-switch${settings?.[row.key] ? ' is-on' : ''}`} role="switch" aria-checked={!!settings?.[row.key]} aria-label={row.label}>
            <span />
          </span>
        )}
        {row.kind === 'volume' && settings && (
          <span className="console-volume" aria-label={`Volume ${settings.consoleVolume}%`}>
            <button tabIndex={-1} onClick={(e) => (e.stopPropagation(), onVolume(-10))} aria-label="Quieter">
              −
            </button>
            <span className="console-volume-bar">
              <span style={{ width: `${settings.consoleVolume}%` }} />
            </span>
            <button tabIndex={-1} onClick={(e) => (e.stopPropagation(), onVolume(10))} aria-label="Louder">
              +
            </button>
          </span>
        )}
        {(row.kind === 'info' || row.kind === 'button') && row.value && <span className="console-setting-value">{row.value}</span>}
        {row.kind === 'pad' && settings && (
          <span className="console-choice">
            <span aria-hidden="true">‹</span>
            <strong>{padComboLabel(settings.overlayPad)}</strong>
            <span aria-hidden="true">›</span>
          </span>
        )}
      </div>
    </>
  );
}
