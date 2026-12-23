import { useEffect, useState, type ReactNode } from 'react';
import { BatteryFull, BatteryLow, BatteryMedium, BatteryWarning, Bell, Gamepad2, Search, X } from 'lucide-react';
import { useApp } from '../../app/store';
import { FlagMark } from '../../components/FlagMark';
import { useNotices } from '../notifications/useNotices';
import { useConsole } from './consoleContext';
import { useNow } from './Idle';

const BATTERY = [
  { Icon: BatteryWarning, text: 'almost empty' },
  { Icon: BatteryLow, text: 'low' },
  { Icon: BatteryMedium, text: 'half full' },
  { Icon: BatteryFull, text: 'full' },
];

/** How full the controller's battery is, asked once a minute; null when unknown. */
function useBattery(connected: boolean) {
  const { api } = useApp();
  const [level, setLevel] = useState<number | null>(null);
  useEffect(() => {
    if (!connected) return setLevel(null);
    let live = true;
    const ask = () =>
      api.controllerBattery().then(
        (l) => live && setLevel(l),
        () => {},
      );
    ask();
    const t = window.setInterval(ask, 60_000);
    return () => {
      live = false;
      window.clearInterval(t);
    };
  }, [api, connected]);
  return level;
}

export type TopButton = 'search' | 'notices';

/** The top of every screen: the flag, whatever belongs to the screen, and what a console shows on the right. */
export function TopBar({ connected, focus = null, children }: { connected: boolean; focus?: TopButton | null; children?: ReactNode }) {
  const { settings, open, exit } = useConsole();
  const { count } = useNotices();
  const battery = useBattery(connected);
  const level = battery === null ? null : BATTERY[battery];
  return (
    <header className="console-top">
      <FlagMark className="console-logo" size={46} />
      {children}
      <div className="console-status">
        <button className={`console-icon${focus === 'search' ? ' is-focused' : ''}`} onClick={() => open({ id: 'search' })} aria-label="Search" tabIndex={-1}>
          <Search />
        </button>
        <button
          className={`console-icon${focus === 'notices' ? ' is-focused' : ''}`}
          onClick={() => open({ id: 'notices' })}
          aria-label={count ? `Notifications, ${count}` : 'Notifications'}
          tabIndex={-1}
        >
          <Bell />
          {count > 0 && <span className="console-count">{count > 99 ? '99+' : count}</span>}
        </button>
        {connected && (
          <span
            className={`console-pad${battery !== null && battery < 2 ? ' is-low' : ''}`}
            role="img"
            aria-label={level ? `Controller battery ${level.text}` : 'Controller connected'}
          >
            <Gamepad2 />
            {level && <level.Icon />}
          </span>
        )}
        {(settings?.consoleClock ?? true) && <Clock />}
        <button className="console-icon console-exit" onClick={exit} aria-label="Exit console mode" title="Exit console mode" tabIndex={-1}>
          <X />
        </button>
      </div>
    </header>
  );
}

function Clock() {
  const now = useNow();
  return <time className="console-clock">{now.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}</time>;
}
