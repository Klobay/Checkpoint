import { useState } from 'react';
import { Bell, LogOut, MonitorX, Moon, Play, Power, PowerOff, RotateCw, Search, Settings2 } from 'lucide-react';
import type { PowerAction } from '../../api';
import { useApp } from '../../app/store';
import { errorText } from '../../lib/errors';
import { useNotices } from '../notifications/useNotices';
import { useResume } from '../play/useResume';
import { useConsole } from './consoleContext';
import { Sheet, type SheetItem } from './Sheet';

const POWER: Record<Exclude<PowerAction, 'sleep'>, { title: string; label: string }> = {
  restart: { title: 'Restart the PC?', label: 'Restart' },
  shutDown: { title: 'Shut down the PC?', label: 'Shut down' },
  quit: { title: 'Quit Checkpoint?', label: 'Quit' },
};

/** The Menu button's panel: the game that runs, the other screens, and turning things off. */
export function ConsoleMenu({ close }: { close(): void }) {
  const { api, lib, confirm, toast } = useApp();
  const { fx, open, exit } = useConsole();
  const [page, setPage] = useState<'menu' | 'power'>('menu');
  const [wasPower, setWasPower] = useState(false);
  const playing = lib?.games.find((g) => g.running) ?? null;
  const resume = useResume(playing);
  const { count } = useNotices();

  const power = async (action: PowerAction) => {
    if (action !== 'sleep') {
      const { title, label } = POWER[action];
      const ok = await confirm({
        title,
        body:
          playing && action !== 'quit'
            ? `${playing.title} is still running. Save in the game first: progress it hasn't saved is lost.`
            : action === 'quit'
              ? 'Your games are no longer watched, and nothing is backed up until you open Checkpoint again.'
              : 'Checkpoint finishes what it is doing first.',
        confirmLabel: label,
        danger: playing !== null && action !== 'quit',
      });
      if (!ok) return;
    }
    close();
    api.power(action).catch((e) => {
      fx('error');
      toast({ tone: 'danger', title: "That didn't work", detail: errorText(e) });
    });
  };

  const menu: SheetItem[] = [
    ...(playing ? [{ label: `Back to ${playing.title}`, icon: Play, run: () => (close(), resume.run()) }] : []),
    { label: 'Search', icon: Search, run: () => open({ id: 'search' }) },
    { label: 'Notifications', icon: Bell, value: count ? String(count) : undefined, run: () => open({ id: 'notices' }) },
    { label: 'Settings', icon: Settings2, run: () => open({ id: 'settings' }) },
    { label: 'Power', icon: Power, first: wasPower, run: () => (fx('select'), setWasPower(true), setPage('power')) },
    { label: 'Exit console mode', icon: LogOut, run: exit },
  ];
  const powers: SheetItem[] = [
    { label: 'Sleep', icon: Moon, run: () => (fx('select'), power('sleep')) },
    { label: 'Restart', icon: RotateCw, run: () => (fx('select'), power('restart')) },
    { label: 'Shut down', icon: PowerOff, run: () => (fx('select'), power('shutDown')) },
    { label: 'Quit Checkpoint', icon: MonitorX, run: () => (fx('select'), power('quit')) },
  ];

  return page === 'menu' ? (
    <Sheet layer="menu" items={menu} onClose={close} />
  ) : (
    <Sheet layer="menu" title="Power" items={powers} onClose={() => (fx('back'), setPage('menu'))} />
  );
}
