// Set Checkpoint's version everywhere it is written down, so a release tag always matches.
// Usage: npm run set-version -- 0.2.0
// Every file is checked first; nothing is written unless all of them can be updated.
import { readFileSync, writeFileSync } from 'node:fs';

const version = process.argv[2];
if (!/^\d+\.\d+\.\d+$/.test(version ?? '')) {
  console.error('Give the new version as three numbers, for example: npm run set-version -- 0.2.0');
  process.exit(1);
}

// Line endings may be \n or \r\n (Windows checkouts), so patterns use \r?\n.
const edits = [
  ['package.json', /("version":\s*")[^"]+(")/],
  ['src-tauri/tauri.conf.json', /("version":\s*")[^"]+(")/],
  ['Cargo.toml', /(\[workspace\.package\]\r?\nversion\s*=\s*")[^"]+(")/],
  ['Cargo.lock', /(name = "checkpoint"\r?\nversion = ")[^"]+(")/],
  ['Cargo.lock', /(name = "checkpoint-core"\r?\nversion = ")[^"]+(")/],
  ['package-lock.json', /^(\{\s*"name":\s*"checkpoint",\s*"version":\s*")[^"]+(")/],
  ['package-lock.json', /("packages":\s*\{\s*"":\s*\{\s*"name":\s*"checkpoint",\s*"version":\s*")[^"]+(")/],
];

const files = new Map();
for (const [file, pattern] of edits) {
  const text = files.get(file) ?? readFileSync(file, 'utf8');
  const count = (text.match(new RegExp(pattern.source, pattern.flags + 'g')) ?? []).length;
  if (count !== 1) {
    console.error(`Couldn't find the version in ${file}. Nothing was changed.`);
    process.exit(1);
  }
  files.set(file, text.replace(pattern, `$1${version}$2`));
}
for (const [file, text] of files) writeFileSync(file, text);

console.log(`Checkpoint is now version ${version}. Commit, then tag v${version} and push the tag.`);
