// Build a release on this PC and put everything to upload to GitHub in release\v<version>\.
// Usage: npm run release -- "What changed in this version"
//
// Needs the signing key made once with:
//   npx tauri signer generate --ci -w "%USERPROFILE%\.tauri\checkpoint.key"
// (or set CHECKPOINT_KEY to the key file's path).
import { copyFileSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { homedir, tmpdir } from 'node:os';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { createInterface } from 'node:readline';

const REPO = 'Klobay/Checkpoint';
const args = process.argv.slice(2);
const skipBuild = args.includes('--no-build'); // reuse the last build (for testing this script)
const notes = args.filter((a) => a !== '--no-build').join(' ').trim() || 'Bug fixes and improvements.';

const version = JSON.parse(readFileSync('src-tauri/tauri.conf.json', 'utf8')).version;
const tag = `v${version}`;

function fail(message) {
  console.error(`\n${message}`);
  process.exit(1);
}

/** Ask a question without showing what is typed. */
function askHidden(question) {
  return new Promise((resolve) => {
    const rl = createInterface({ input: process.stdin, output: process.stdout, terminal: true });
    rl._writeToOutput = (s) => {
      if (s.startsWith(question)) rl.output.write(s);
    };
    rl.question(question, (answer) => {
      rl.output.write('\n');
      rl.close();
      resolve(answer);
    });
  });
}

const keyFile = process.env.CHECKPOINT_KEY || join(homedir(), '.tauri', 'checkpoint.key');
const pubFile = `${keyFile}.pub`;
if (!existsSync(keyFile) || !existsSync(pubFile)) {
  fail(
    `The signing key wasn't found at ${keyFile}.\n` +
      'Make it once with:\n  npx tauri signer generate --ci -w "%USERPROFILE%\\.tauri\\checkpoint.key"',
  );
}

/** True when the key signs with this password; a quick test before the long build. */
function keyWorks(password) {
  const probe = join(tmpdir(), `checkpoint-key-test-${process.pid}.txt`);
  writeFileSync(probe, 'test');
  const r = spawnSync('npx', ['tauri', 'signer', 'sign', '-f', JSON.stringify(keyFile), JSON.stringify(probe)], {
    shell: true,
    stdio: 'ignore',
    env: { ...process.env, TAURI_SIGNING_PRIVATE_KEY_PASSWORD: password },
  });
  rmSync(probe, { force: true });
  rmSync(`${probe}.sig`, { force: true });
  return r.status === 0;
}

if (!skipBuild) {
  // A key made without a password needs no question.
  let password = process.env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD ?? '';
  if (!keyWorks(password)) {
    password = await askHidden('Signing key password: ');
    if (!keyWorks(password)) fail('That password is wrong for the key.');
  }
  console.log(`\nBuilding Checkpoint ${version}. This takes a few minutes…\n`);
  const run = spawnSync('npx', ['tauri', 'build', '--config', 'src-tauri/tauri.release.conf.json'], {
    stdio: 'inherit',
    shell: true,
    env: {
      ...process.env,
      TAURI_SIGNING_PRIVATE_KEY: readFileSync(keyFile, 'utf8').trim(),
      TAURI_SIGNING_PRIVATE_KEY_PASSWORD: password,
      // Built into the app so it can check that updates really come from you.
      CHECKPOINT_UPDATER_PUBKEY: readFileSync(pubFile, 'utf8').trim(),
    },
  });
  if (run.status !== 0) fail('The build failed. Read the messages above.');
}

const bundle = join('target', 'release', 'bundle');
const setup = `Checkpoint_${version}_x64-setup.exe`;
const files = {
  setup: join(bundle, 'nsis', setup),
  sig: join(bundle, 'nsis', `${setup}.sig`),
  portable: join('target', 'release', 'checkpoint.exe'),
};
for (const [what, path] of Object.entries(files)) {
  if (!existsSync(path)) fail(`Expected the ${what} file at ${path}, but it isn't there. Run the build again.`);
}

const out = join('release', tag);
mkdirSync(out, { recursive: true });
copyFileSync(files.setup, join(out, setup));
copyFileSync(files.portable, join(out, `Checkpoint_${version}_x64_portable.exe`));

// What installed copies read to find this update. The signature proves the installer is yours.
const latest = {
  version,
  notes,
  pub_date: new Date().toISOString(),
  platforms: {
    'windows-x86_64': {
      signature: readFileSync(files.sig, 'utf8').trim(),
      url: `https://github.com/${REPO}/releases/download/${tag}/${setup}`,
    },
  },
};
writeFileSync(join(out, 'latest.json'), JSON.stringify(latest, null, 2) + '\n');

console.log(`
Done. Upload these 3 files from ${out}:
  ${setup}
  Checkpoint_${version}_x64_portable.exe
  latest.json

1. Open https://github.com/${REPO}/releases/new
2. Choose a tag: type ${tag} and pick "Create new tag".
3. Title: Checkpoint ${tag}
4. Drag the 3 files into the box, then click Publish release.
`);
