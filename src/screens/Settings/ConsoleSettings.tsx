import { Gamepad2 } from 'lucide-react';
import { useApp } from '../../app/store';
import { Button } from '../../components/Button';
import { Select } from '../../components/Select';
import { Switch } from '../../components/Switch';
import { PAD_COMBOS, padComboLabel } from '../../lib/overlaySettings';
import { Section, type SettingsProps } from './Section';
import { ShortcutField } from './ShortcutField';

/** Console mode, the overlay, and what games do behind them. */
export function ConsoleSettings({ s, save }: SettingsProps) {
  const { setConsoleMode } = useApp();
  return (
    <>
      <Section title="Console mode" desc="Your library full screen, made for a controller and a TV. Also opens with F11.">
        <Button icon={<Gamepad2 size={16} />} onClick={() => setConsoleMode(true)}>
          Open console mode
        </Button>
        <Switch
          id="start-console"
          checked={s.startConsole}
          onChange={(v) => save({ ...s, startConsole: v })}
          label="Start in console mode"
          hint="Checkpoint opens straight into it. Sounds, vibration and more are in console mode's own settings."
        />
      </Section>

      <Section title="Overlay" desc="Opens over the game you're playing: back up, stop the game, take a screenshot or start another game.">
        <Switch
          id="overlay-enabled"
          checked={s.overlayEnabled}
          onChange={(v) => save({ ...s, overlayEnabled: v })}
          label="Use the overlay"
          hint="A game in exclusive full screen steps aside and comes back when you close it."
        />
        <div className={`field-row${s.overlayEnabled ? '' : ' is-disabled'}`} inert={!s.overlayEnabled}>
          <div className="field">
            <span className="field-label">Keyboard shortcut</span>
            <ShortcutField value={s.overlayShortcut} onChange={(v) => save({ ...s, overlayShortcut: v })} disabled={!s.overlayEnabled} />
          </div>
          <div className="field">
            <span className="field-label" id="overlay-pad-label">
              Controller buttons, held together
            </span>
            <Select
              labelId="overlay-pad-label"
              value={s.overlayPad}
              options={PAD_COMBOS.map((c) => ({ value: c, label: padComboLabel(c) }))}
              onChange={(v) => save({ ...s, overlayPad: v })}
            />
          </div>
        </div>
      </Section>

      <Section title="Games behind Checkpoint" desc="What a running game does while the overlay or console mode is in front of it.">
        <Switch
          id="pause-games"
          checked={s.pauseGames}
          onChange={(v) => save({ ...s, pauseGames: v })}
          label="Pause the game"
          hint="Freezes it, so it doesn't react to the controller or keyboard. Playing online? Turn it off for that game in its ⋯ menu."
        />
      </Section>
    </>
  );
}
