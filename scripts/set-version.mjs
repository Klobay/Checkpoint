// Set Checkpoint's version everywhere it is written down, so a release tag always matches.
// Usage: npm run set-version -- 0.2.0
import { readFileSync, writeFileSync } from 'node:fs';

const version = process.argv[2];
if (!/^\d+\.\d+\.\d+$/.test(version ?? '')) {
  console.error('Give the new version as three numbers, for example: npm run set-version -- 0.2.0');
  process.exit(1);
}

/** Replace exactly one match of `pattern` in `file`, or stop with an error. */
function replaceOnce(file, pattern, replacement) {
  const text = readFileSync(file, 'utf8');
  const matches = text.match(new RegExp(pattern.source, pattern.flags.includes('g') ? pattern.flags : pattern.flags + 'g'));
  if (!matches || matches.length !== 1) {
    console.error(`Couldn't find the version in ${file}.`);
    process.exit(1);
  }
  writeFileSync(file, text.replace(pattern, replacement));
}

replaceOnce('package.json', /("version":\s*")[^"]+(")/, `$1${version}$2`);
replaceOnce('src-tauri/tauri.conf.json', /("version":\s*")[^"]+(")/, `$1${version}$2`);
replaceOnce('Cargo.toml', /(\[workspace\.package\]\s*\nversion\s*=\s*")[^"]+(")/, `$1${version}$2`);
replaceOnce('Cargo.lock', /(name = "checkpoint"\nversion = ")[^"]+(")/, `$1${version}$2`);
replaceOnce('Cargo.lock', /(name = "checkpoint-core"\nversion = ")[^"]+(")/, `$1${version}$2`);

const lock = JSON.parse(readFileSync('package-lock.json', 'utf8'));
lock.version = version;
if (lock.packages?.['']) lock.packages[''].version = version;
writeFileSync('package-lock.json', JSON.stringify(lock, null, 2) + '\n');

console.log(`Checkpoint is now version ${version}. Commit, then tag v${version} and push the tag.`);
