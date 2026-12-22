import { describe, expect, it } from 'vitest';
import pkg from '../../package.json?raw';
import { parseChangelog, releaseFor } from './changelog';

describe('parseChangelog', () => {
  const text = [
    '# Changelog',
    'Intro text that belongs to no release.',
    '## 1.2.0',
    'A short brief',
    'on two lines.',
    '### New',
    '- **Thing:** does stuff.',
    '- Plain change.',
    '### Fixed',
    '- **Bug:** gone.',
    '## v1.1.0 (2026-01-01)',
    'Older.',
    '### Fixed',
    '- One fix.',
  ].join('\n');

  it('reads each release with its brief and groups', () => {
    const [a, b] = parseChangelog(text);
    expect(a.version).toBe('1.2.0');
    expect(a.brief).toBe('A short brief on two lines.');
    expect(a.groups.map((g) => g.title)).toEqual(['New', 'Fixed']);
    expect(a.groups[0].changes).toEqual([
      { title: 'Thing', text: 'Does stuff.' },
      { title: null, text: 'Plain change.' },
    ]);
    expect(b.version).toBe('1.1.0');
    expect(b.groups[0].changes).toEqual([{ title: null, text: 'One fix.' }]);
  });
});

describe('CHANGELOG.md', () => {
  it('has an entry for the version being built', () => {
    const { version } = JSON.parse(pkg) as { version: string };
    const release = releaseFor(version);
    expect(release, `Add a "## ${version}" section to CHANGELOG.md`).not.toBeNull();
    expect(release!.brief.length).toBeGreaterThan(0);
    expect(release!.groups.some((g) => g.changes.length > 0)).toBe(true);
  });
});
