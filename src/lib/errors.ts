/**
 * Every error the app shows goes through here, so the user reads what happened
 * and what to do. Technical text is kept as `details` (shown in Activity).
 *
 * The backend already explains most errors as "<what happened>. <what to do>.
 * Details: <raw>"; raw errors that reach the UI another way are matched here.
 */
export interface Explained {
  message: string;
  details?: string;
}

const RAW: [RegExp, string][] = [
  [
    /os error 5\)|access is denied|permission denied/i,
    "Windows didn't allow Checkpoint to change a file. Close the game and any program using its saves, check the folder isn't read-only, then try again.",
  ],
  [
    /os error 3[23]\)|being used by another process|locked a portion/i,
    'Another program has the file open, such as the game or OneDrive. Close it, wait for syncing to finish, then try again.',
  ],
  [
    /os error (112|39|28)\)|not enough space|no space left|disk is full/i,
    'The drive is full. Free some space, or choose a history folder on another drive in Settings, then try again.',
  ],
  [
    /os error [23]\)|cannot find the (file|path)|no such file/i,
    "A file or folder Checkpoint needs isn't there anymore. Scan again; if it was on a USB or network drive, connect it first.",
  ],
  [
    /failed to fetch|network|timed? ?out|dns|connection (refused|reset)|unreachable/i,
    'Checkpoint couldn\'t connect. Check your internet connection and try again.',
  ],
  [
    /invalid zip|not a zip|invalid archive|checksum/i,
    "This backup file is damaged or isn't a Checkpoint backup. Pick another version, or check the file finished copying.",
  ],
];

/** Looks like a raw technical message rather than a sentence for people. */
const TECHNICAL = /os error|\berrno\b|panicked|unwrap|undefined|null|\[object|^\{/i;

export function explainError(e: unknown): Explained {
  let text: string;
  if (e instanceof Error) text = e.message;
  else if (typeof e === 'string') text = e;
  else {
    try {
      text = JSON.stringify(e) ?? String(e);
    } catch {
      text = String(e);
    }
  }
  text = text.replace(/^Error: /, '').trim();

  const at = text.indexOf(' Details: ');
  if (at >= 0) return { message: text.slice(0, at).trim(), details: text.slice(at + ' Details: '.length).trim() };

  for (const [re, message] of RAW) if (re.test(text)) return { message, details: text };

  if (!text || TECHNICAL.test(text)) {
    return {
      message: 'Something went wrong. Try again; if it keeps happening, restart Checkpoint.',
      details: text || undefined,
    };
  }
  return { message: text };
}

/** Just the sentence to show. */
export const errorText = (e: unknown) => explainError(e).message;
