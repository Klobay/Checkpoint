/**
 * A loader that never runs twice at once. Calls made while it runs are answered by one more
 * run after it, so a burst of events loads twice at most and the newest answer always wins.
 */
export function coalesce(run: () => Promise<void>): () => Promise<void> {
  let current: Promise<void> | null = null;
  let next: Promise<void> | null = null;
  const start = (): Promise<void> =>
    (current = run().finally(() => {
      current = null;
    }));
  return () => {
    if (!current) return start();
    return (next ??= current
      .catch(() => {})
      .then(() => {
        next = null;
        return start();
      }));
  };
}
