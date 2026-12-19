// Build a release on this PC and put the files to upload to GitHub in release\v<version>\.
// Usage: npm run release
import { copyFileSync, existsSync, mkdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';

const REPO = 'Klobay/Checkpoint';
const skipBuild = process.argv.includes('--no-build'); // reuse the last build (for testing this script)
const version = JSON.parse(readFileSync('src-tauri/tauri.conf.json', 'utf8')).version;
const tag = `v${version}`;

function fail(message) {
  console.error(`\n${message}`);
  process.exit(1);
}

if (!skipBuild) {
  console.log(`\nBuilding Checkpoint ${version}. This takes a few minutes…\n`);
  const run = spawnSync('npx', ['tauri', 'build'], { stdio: 'inherit', shell: true });
  if (run.status !== 0) fail('The build failed. Read the messages above.');
}

const setup = `Checkpoint_${version}_x64-setup.exe`;
const portable = `Checkpoint_${version}_x64_portable.exe`;
const from = {
  [setup]: join('target', 'release', 'bundle', 'nsis', setup),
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
