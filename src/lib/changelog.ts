import raw from '../../CHANGELOG.md?raw';

export interface Change {
  title: string | null;
  text: string;
}

export interface ChangeGroup {
  title: string;
  changes: Change[];
}

export interface Release {
  version: string;
  brief: string;
  groups: ChangeGroup[];
}

function change(line: string): Change {
  const m = /^\*\*(.+?):\*\*\s*(.*)$/.exec(line);
  // The title stands on its own line in the app, so its text starts like a sentence.
  return m ? { title: m[1], text: m[2].charAt(0).toUpperCase() + m[2].slice(1) } : { title: null, text: line };
}

export function parseChangelog(text: string): Release[] {
  const releases: Release[] = [];
  let release: Release | null = null;
  let group: ChangeGroup | null = null;
  const brief: string[] = [];
  const closeBrief = () => {
    if (release && !release.brief) release.brief = brief.join(' ').trim();
    brief.length = 0;
  };
  for (const rawLine of text.split(/\r?\n/)) {
    const line = rawLine.trim();
    if (line.startsWith('## ')) {
      closeBrief();
      release = { version: line.slice(3).trim().replace(/^v/i, '').split(/\s+/)[0], brief: '', groups: [] };
      releases.push(release);
      group = null;
    } else if (!release) {
      continue;
    } else if (line.startsWith('### ')) {
      closeBrief();
      group = { title: line.slice(4).trim(), changes: [] };
      release.groups.push(group);
    } else if (line.startsWith('- ') && group) {
      group.changes.push(change(line.slice(2).trim()));
    } else if (line && !group) {
      brief.push(line);
    }
  }
  closeBrief();
  return releases;
}

const RELEASES = parseChangelog(raw);

export function releaseFor(version: string): Release | null {
  const v = version.replace(/^v/i, '');
  return RELEASES.find((r) => r.version === v) ?? null;
}
