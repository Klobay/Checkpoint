import { useEffect, useState, useSyncExternalStore } from 'react';
import { useApp } from '../../app/store';
import { Button } from '../../components/Button';
import { Dialog } from '../../components/Dialog';
import { releaseFor, type Release } from '../../lib/changelog';

let open = false;
const subs = new Set<() => void>();
const setOpen = (next: boolean) => {
  open = next;
  subs.forEach((cb) => cb());
};

export const showWhatsNew = () => setOpen(true);

const subscribe = (cb: () => void) => {
  subs.add(cb);
  return () => {
    subs.delete(cb);
  };
};

/** What's new in the running version: shown once after each update, and from Settings > About. */
export function WhatsNew({ ready }: { ready: boolean }) {
  const { api, consoleMode } = useApp();
  const isOpen = useSyncExternalStore(subscribe, () => open);
  const [release, setRelease] = useState<Release | null>(null);

  useEffect(() => {
    let live = true;
    api.appInfo().then((info) => live && setRelease(releaseFor(info.version)), () => {});
    return () => {
      live = false;
    };
  }, [api]);

  useEffect(() => {
    if (!ready || !release) return;
    let live = true;
    api.getSettings().then((s) => {
      if (!live || s.lastSeenVersion === release.version) return;
      setOpen(true);
      api.markVersionSeen(release.version).catch(() => {});
    }, () => {});
    return () => {
      live = false;
    };
  }, [api, ready, release]);

  return (
    <Dialog
      open={isOpen && release !== null}
      onClose={() => setOpen(false)}
      title={release ? `What's new in ${release.version}` : "What's new"}
      marker="WHAT'S NEW"
      width={620}
      footer={
        <Button variant="primary" onClick={() => setOpen(false)} data-autofocus>
          Got it
        </Button>
      }
    >
      {release && (
        <div className="whats-new">
          <p className="whats-new-brief">{release.brief}</p>
          {release.groups.map((g) => (
            <section key={g.title} className="whats-new-group">
              <h3>{g.title}</h3>
              <ul>
                {g.changes.map((c, i) => (
                  <li key={i} tabIndex={consoleMode ? 0 : -1}>
                    {c.title && <strong>{c.title}</strong>}
                    <span>{c.text}</span>
                  </li>
                ))}
              </ul>
            </section>
          ))}
        </div>
      )}
    </Dialog>
  );
}
