import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { AnimatePresence, motion } from "motion/react";
import { Bell as BellIcon, CheckCircle2 } from "lucide-react";
import { useApp } from "../../app/store";
import type { GameView } from "../../api";
import { Button } from "../../components/Button";
import { Cover } from "../../components/Cover";
import { formatRelative, plural } from "../../lib/format";
import { notifications } from "../../lib/library";
import { errorText } from "../../lib/errors";
import { dur, ease } from "../../lib/motion";

/** Games that need something from the user: an answer, a backup or a restore. */
export function Bell() {
  const { lib, api, backup, backingUp, openGame, toast, refresh } = useApp();
  const [open, setOpen] = useState(false);
  const [bulk, setBulk] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const panel = useRef<HTMLDivElement>(null);
  // The panel lives on <body>: a blur inside the (blurred) top bar would only see the bar.
  const [pos, setPos] = useState({ top: 100, right: 12 });
  const n = notifications(lib?.games ?? []);

  useEffect(() => {
    if (!open) return;
    const onDown = (e: PointerEvent) => {
      const t = e.target as Node;
      if (!root.current?.contains(t) && !panel.current?.contains(t))
        setOpen(false);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        // Handled here only: don't also leave the page.
        e.preventDefault();
        setOpen(false);
        button.current?.focus();
      }
    };
    window.addEventListener("pointerdown", onDown);
    window.addEventListener("keydown", onKey, true);
    return () => {
      window.removeEventListener("pointerdown", onDown);
      window.removeEventListener("keydown", onKey, true);
    };
  }, [open]);

  const go = (g: GameView) => {
    setOpen(false);
    openGame(g.key);
  };

  const backupAll = async () => {
    setBulk(true);
    try {
      const done = await api.backupAllChanged();
      toast({
        tone: "success",
        title: `${plural(done.length, "game")} backed up`,
        detail: "Their saves are in the vault.",
      });
      refresh();
    } catch (e) {
      toast({
        tone: "danger",
        title: "Some backups failed",
        detail: errorText(e),
      });
    } finally {
      setBulk(false);
    }
  };

  const row = (
    g: GameView,
    detail: string,
    action?: { label: string; run(): void; busy?: boolean },
  ) => (
    <li key={g.key} className="notice">
      <button className="notice-main" onClick={() => go(g)}>
        <Cover game={g} className="notice-cover" />
        <span className="notice-text">
          <span className="truncate">{g.title}</span>
          <span className="faint truncate">{detail}</span>
        </span>
      </button>
      {action && (
        <Button
          size="sm"
          onClick={action.run}
          loading={action.busy}
          disabled={bulk}
        >
          {action.label}
        </Button>
      )}
    </li>
  );

  return (
    <div className="bell" ref={root}>
      <button
        ref={button}
        className={`icon-btn${open ? " is-active" : ""}`}
        onClick={() => {
          const r = button.current?.getBoundingClientRect();
          if (r) setPos({ top: r.bottom + 8, right: Math.max(8, window.innerWidth - r.right - 4) });
          setOpen((o) => !o);
        }}
        aria-label={n.count ? `Notifications, ${n.count}` : "Notifications"}
        aria-expanded={open}
        aria-haspopup="dialog"
        title="Notifications"
      >
        <BellIcon size={17} strokeWidth={1.8} />
        {n.count > 0 && (
          <span className="bell-badge">{n.count > 99 ? "99+" : n.count}</span>
        )}
      </button>
      {createPortal(
        <AnimatePresence>
          {open && (
            <motion.div
              ref={panel}
              style={pos}
              className="bell-panel"
              role="dialog"
              aria-label="Notifications"
              initial={{ opacity: 0, y: -4 }}
              animate={{
                opacity: 1,
                y: 0,
                transition: { duration: dur.med, ease },
              }}
              exit={{
                opacity: 0,
                y: -4,
                transition: { duration: dur.fast, ease },
              }}
            >
              <div className="bell-head">
                <span>Notifications</span>
                {n.count > 0 && <span className="faint">{n.count}</span>}
              </div>
              {n.count === 0 ? (
                <div className="bell-empty">
                  <CheckCircle2 size={22} />
                  <span>All caught up</span>
                  <span className="faint">
                    Every game's saves are backed up.
                  </span>
                </div>
              ) : (
                <div className="bell-body">
                  {n.review.length > 0 && (
                    <section>
                      <h4 className="bell-section tone-warning">
                        Needs a look
                      </h4>
                      <ul>
                        {n.review.map((g) =>
                          row(g, "Pick which save is in its folder", {
                            label: "Open",
                            run: () => go(g),
                          }),
                        )}
                      </ul>
                    </section>
                  )}
                  {n.backup.length > 0 && (
                    <section>
                      <div className="bell-section-row">
                        <h4 className="bell-section tone-warning">
                          Needs a backup
                        </h4>
                        {n.backup.length > 1 && (
                          <Button
                            size="sm"
                            variant="ghost"
                            onClick={backupAll}
                            loading={bulk}
                          >
                            Back up all {n.backup.length}
                          </Button>
                        )}
                      </div>
                      <ul>
                        {n.backup.map((g) =>
                          row(
                            g,
                            g.status === "neverBackedUp"
                              ? "Never backed up"
                              : `Saved ${formatRelative(g.lastModified)}, not backed up yet`,
                            {
                              label: "Back up",
                              run: () => backup(g),
                              busy: backingUp.has(g.key),
                            },
                          ),
                        )}
                      </ul>
                    </section>
                  )}
                  {n.restore.length > 0 && (
                    <section>
                      <h4 className="bell-section tone-info">
                        Ready to restore
                      </h4>
                      <ul>
                        {n.restore.map((g) =>
                          row(g, "A backup is waiting in the vault", {
                            label: "Open",
                            run: () => go(g),
                          }),
                        )}
                      </ul>
                    </section>
                  )}
                </div>
              )}
            </motion.div>
          )}
        </AnimatePresence>,
        document.body,
      )}
    </div>
  );
}
