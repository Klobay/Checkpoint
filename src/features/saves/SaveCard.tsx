import { useEffect, useRef, useState } from 'react';
import { AnimatePresence, motion } from 'motion/react';
import { ArrowLeftRight, ChevronDown, Pencil, Trash2 } from 'lucide-react';
import type { BackupEntry, SaveView } from '../../api';
import { Button } from '../../components/Button';
import { saveMeta } from '../../lib/saves';
import { dur, ease, stagger } from '../../lib/motion';
import { BackupRow } from '../backups/BackupRow';

interface Props {
  save: SaveView;
  /** Its backups, newest first. */
  backups: BackupEntry[];
  /** The name of the save being played. */
  playing: string;
  expanded: boolean;
  switching: boolean;
  disabled: boolean;
  onToggle(): void;
  onSwitch(): void;
  /** False for games whose saves can't be swapped safely (Xbox app). */
  canSwitch: boolean;
  /** Shown on Switch and Delete when they are disabled. */
  disabledReason?: string;
  onRename(name: string): void;
  onDelete(): void;
}

export function SaveCard({ save, backups, playing, expanded, switching, disabled, disabledReason, canSwitch, onToggle, onSwitch, onRename, onDelete }: Props) {
  const [editing, setEditing] = useState(false);
  const [name, setName] = useState(save.name);
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => setName(save.name), [save.name]);
  useEffect(() => {
    if (editing) input.current?.select();
  }, [editing]);

  const commit = () => {
    setEditing(false);
    const n = name.trim();
    if (!n) return setName(save.name);
    if (n !== save.name) onRename(n);
  };

  return (
    <motion.div layout="position" className="save-card" transition={{ duration: dur.med, ease }}>
      <div className="save-main">
        <div className="save-title">
          {editing ? (
            <input
              ref={input}
              className="input input-sm input-inline"
              value={name}
              maxLength={60}
              aria-label="Save name"
              onChange={(e) => setName(e.target.value)}
              onBlur={commit}
              onKeyDown={(e) => {
                if (e.key === 'Enter') commit();
                if (e.key === 'Escape') {
                  e.stopPropagation();
                  setName(save.name);
                  setEditing(false);
                }
              }}
            />
          ) : (
            <button className="save-name" onClick={() => setEditing(true)} title="Rename">
              {save.name}
            </button>
          )}
          <AnimatePresence initial={false}>
            {save.active && (
              <motion.span
                className="playing-marker"
                initial={{ opacity: 0, scale: 0.9 }}
                animate={{ opacity: 1, scale: 1, transition: { duration: dur.med, ease } }}
                exit={{ opacity: 0, transition: { duration: dur.fast } }}
              >
                Playing now
              </motion.span>
            )}
          </AnimatePresence>
        </div>
        <div className="save-meta">{saveMeta(save)}</div>
      </div>
      <div className="save-actions">
        {!save.active && canSwitch && (
          <Button
            size="sm"
            variant="secondary"
            icon={<ArrowLeftRight size={14} />}
            loading={switching}
            disabled={disabled || !save.latestId}
            title={disabled ? disabledReason : undefined}
            onClick={onSwitch}
          >
            {switching ? 'Switching…' : 'Switch'}
          </Button>
        )}
        <Button size="sm" variant="ghost" label="Rename" icon={<Pencil size={14} />} onClick={() => setEditing(true)} />
        {!save.active && <Button size="sm" variant="ghost" label="Delete save" icon={<Trash2 size={14} />} onClick={onDelete} disabled={disabled} />}
        {save.versions > 0 && (
          <Button
            size="sm"
            variant="ghost"
            label={expanded ? 'Hide earlier backups' : 'Earlier backups'}
            icon={<ChevronDown size={14} className={`chevron${expanded ? ' is-open' : ''}`} />}
            onClick={onToggle}
            aria-expanded={expanded}
          />
        )}
      </div>
      <AnimatePresence initial={false}>
        {expanded && (
          <motion.div
            className="save-backups"
            initial={{ height: 0, opacity: 0 }}
            animate={{ height: 'auto', opacity: 1, transition: { duration: dur.slow, ease } }}
            exit={{ height: 0, opacity: 0, transition: { duration: dur.med, ease } }}
          >
            <div className="save-backups-inner">
              {backups.map((b, i) => (
                <motion.div key={b.id} {...stagger(i)}>
                  <BackupRow entry={b} from={save.active ? undefined : { save: save.name, playing }} blocked={disabledReason} />
                </motion.div>
              ))}
            </div>
          </motion.div>
        )}
      </AnimatePresence>
    </motion.div>
  );
}
