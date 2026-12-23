/** The on-screen keyboard's keys: like a keyboard's, ten to a row. */
export const ROWS: string[][] = ['1234567890', 'qwertyuiop', "asdfghjkl'", 'zxcvbnm-.&'].map((r) => [...r]);

/** The text after pressing a key: a character, 'space' or 'delete'. */
export function typeKey(text: string, key: string, max: number): string {
  if (key === 'delete') return [...text].slice(0, -1).join('');
  if (key === 'space') return !text || text.endsWith(' ') || text.length >= max ? text : `${text} `;
  return text.length >= max ? text : text + key;
}

/** Whether the next letter starts the name, and so is a capital. */
export const startsName = (text: string) => text === '';
