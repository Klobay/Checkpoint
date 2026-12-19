# Building and releasing Checkpoint

## Build on your PC

From the Checkpoint folder:

```bash
npm ci
```

```bash
npm run tauri build
```

This makes three files:

| File | What it is |
|---|---|
| `target\release\bundle\nsis\Checkpoint_<version>_x64-setup.exe` | The installer (recommended) |
| `target\release\bundle\msi\Checkpoint_<version>_x64_en-US.msi` | The same, as an MSI for IT tools |
| `target\release\checkpoint.exe` | The portable app: runs without installing |

The portable app needs the Microsoft Edge WebView2 runtime, which Windows 10 and 11 already have.
Like the installed app, it keeps its settings in `%APPDATA%\app.checkpoint.desktop`.

A build made this way can't update itself: its **Check for updates** button says updates aren't
set up. Only builds from the release workflow below carry the key that updates need.

## How updates work

Installed copies of Checkpoint read
`https://github.com/Klobay/Checkpoint/releases/latest/download/latest.json`.
That file names the newest release and links to its signed installer. So every time you publish
a release with the steps below, installed copies offer it: within a day, or at once when the user
clicks **Check for updates** in Settings › About. They show an orange dot with the new version on
**Settings**, and **Install and restart** installs it.

Each update is signed. The app checks the signature before installing, so only releases built
with your private key are accepted.

Portable copies also show the dot, but they can't replace themselves. Their **Download** button
opens the release page.

This needs the repository to stay **public**: the app downloads updates without signing in to
GitHub.

## One-time setup

1. **Create the signing key** on your PC, in the Checkpoint folder:

   ```bash
   npx tauri signer generate -w "%USERPROFILE%\.tauri\checkpoint.key"
   ```

   Choose a password when asked. This writes the private key to
   `%USERPROFILE%\.tauri\checkpoint.key` and the public key to `checkpoint.key.pub` next to it.
   Keep the private key and password safe and never commit them. If you lose them, installed
   copies can't accept new updates until people reinstall by hand.

2. **Add the key to the repository**: `Klobay/Checkpoint` › Settings › Secrets and variables › Actions.

   | Tab | Name | Value |
   |---|---|---|
   | Secrets | `TAURI_SIGNING_PRIVATE_KEY` | The whole contents of `checkpoint.key` |
   | Secrets | `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | The password from step 1 |
   | Variables | `UPDATER_PUBKEY` | The whole contents of `checkpoint.key.pub` |

3. **Allow the workflow to publish releases**: Settings › Actions › General › Workflow
   permissions › **Read and write permissions**.

## Each release

1. Set the new version (it changes `package.json`, `src-tauri/tauri.conf.json`, `Cargo.toml`
   and the lock files together):

   ```bash
   npm run set-version -- 0.2.0
   ```

2. Commit and push to `main`:

   ```bash
   git commit -am "Release 0.2.0: what changed in this version"
   ```

   ```bash
   git push
   ```

3. Tag the commit and push the tag:

   ```bash
   git tag v0.2.0
   ```

   ```bash
   git push origin v0.2.0
   ```

The **release** workflow then builds and publishes release `v0.2.0` with the installer, the MSI,
`Checkpoint_0.2.0_x64_portable.exe`, the `.sig` signature files and `latest.json`. It takes about
15 minutes; watch it under the repository's **Actions** tab. It stops early with a clear message
if the tag and the version don't match or the key is missing.

The release notes are the tagged commit's message, so write what changed there, for example
`git commit -am "Release 0.2.0: covers for more games, faster scans"`. The same text shows in
Settings › About next to the update. Editing the notes on GitHub later changes the release page
only, not what the app shows.

Don't mark a release as a pre-release or a draft if you want copies to update to it: GitHub's
"latest" link skips those.
