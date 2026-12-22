// Build a release on this PC and put the files to upload to GitHub in release\v<version>\.
// Usage: npm run release
import { copyFileSync, existsSync, mkdirSync, readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { spawnSync } from 'node:child_process';

const REPO = 'Klobay/Checkpoint';
const skipBuild = process.argv.includes('--no-build'); // reuse the last build (for testing this script)
const version = JSON.parse(readFileSync('src-tauri/tauri.conf.json', 'utf8')).version;
const tag = `v${version}`;

function fail(message) {
  console.error(`\n${message}`);
  process.exit(1);
}

const changelog = readFileSync('CHANGELOG.md', 'utf8');
if (!new RegExp(`^## v?${version.replaceAll('.', '\\.')}\\b`, 'm').test(changelog)) {
  fail(`CHANGELOG.md has no "## ${version}" section. Write what changed there first: the app shows it after the update.`);
}

const setup = `Checkpoint_${version}_x64-setup.exe`;
const portable = `Checkpoint_${version}_x64_portable.exe`;
// The standard installer Tauri makes; it goes inside Checkpoint's own setup window.
const nsis = join('target', 'release', 'bundle', 'nsis', setup);

function step(what, command, args, env = {}) {
  console.log(`\n${what}\n`);
  const run = spawnSync(command, args, { stdio: 'inherit', shell: true, env: { ...process.env, ...env } });
  if (run.status !== 0) fail('That step failed. Read the messages above.');
}

if (!skipBuild && !existsSync(join('node_modules', '@tauri-apps', 'cli'))) {
  // Without it, npx fetches an unrelated package called "tauri" and fails with a confusing message.
  fail('The build tools are not installed here. Run "npm install --include=dev" first, then "npm run release" again.');
}
if (!skipBuild) {
  step(`Building Checkpoint ${version}. This takes a few minutes…`, 'npx', ['tauri', 'build']);
  if (!existsSync(nsis)) fail(`Expected ${nsis}, but it isn't there. Run the build again.`);
  step('Building the setup window…', 'npm', ['run', 'build:installer']);
  step('Putting Checkpoint inside the setup window…', 'cargo', ['build', '--release', '-p', 'checkpoint-setup'], {
    CHECKPOINT_PAYLOAD: resolve(nsis),
  });
}

const from = {
  [setup]: join('target', 'release', 'checkpoint-setup.exe'),
  [portable]: join('target', 'release', 'checkpoint.exe'),
};
const out = join('release', tag);
mkdirSync(out, { recursive: true });
for (const [name, path] of Object.entries(from)) {
  if (!existsSync(path)) fail(`Expected ${path}, but it isn't there. Run the build again.`);
  copyFileSync(path, join(out, name));
}

console.log(`
Done. Upload these 2 files from ${out}:
  ${setup}
  ${portable}

1. Open https://github.com/${REPO}/releases/new
2. Choose a tag: type ${tag} and pick "Create new tag".
3. Title: Checkpoint ${tag}. In the description, write what changed (the app shows it).
4. Drag the 2 files in, then click Publish release.
`);
