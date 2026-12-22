import type { SecondPlaceStatus } from '../api';
import { errorText } from './errors';
import { formatRelative } from './format';

/** One line on how the copy in the second place is doing. */
export function secondPlaceText(s: SecondPlaceStatus, now = Date.now()): string {
  if (!s.available) return `Not connected · ${s.lastCopied ? `last copied ${formatRelative(s.lastCopied, now)}` : 'nothing copied yet'}`;
  if (s.copying) return `Copying… ${s.waiting} left`;
  if (s.error) return errorText(s.error);
  if (!s.lastCopied) return 'Nothing copied yet';
  return `Up to date · copied ${formatRelative(s.lastCopied, now)}`;
}
