# Releasing Checkpoint

Installed copies of Checkpoint ask GitHub for the newest release of `Klobay/Checkpoint`. If its
tag (such as `v0.2.0`) is newer than the app, they show an orange dot with the version on
**Settings**, and **Install and restart** in Settings › General downloads the release's
`-setup.exe` and runs it.

## Each release

1. Set the new version:

   ```bash
   npm run set-version -- 0.2.0
   ```

2. Write what changed in a `## 0.2.0` section at the top of `CHANGELOG.md`: a one-line brief,
   then **New**, **Improved** and **Fixed** groups with one `- ` line per change. The app shows
   this section once after the update, and any time from **About this update** in Settings ›
   About and in console mode's settings. `npm test` and `npm run release` stop if the section is missing.

3. Build:

   ```bash
   npm run release
   ```

   It builds the app, then Checkpoint's own setup window with the standard installer inside it,
   and puts 2 files in `release\v0.2.0`: `Checkpoint_0.2.0_x64-setup.exe` (the setup window) and
   `Checkpoint_0.2.0_x64_portable.exe`.

4. Upload them: open https://github.com/Klobay/Checkpoint/releases/new, type the tag `v0.2.0`
   and choose **Create new tag**, paste the brief from `CHANGELOG.md` in the description (the app
   shows it next to the update), drag in the 2 files, and click **Publish release**.

Installed copies find the update within a day, or at once with **Check for updates**.
Don't tick **Set as a pre-release**: the app only looks at the latest full release.

Commit the version change whenever you like (`git commit -am "Release 0.2.0"`, then `git push`).

## Notes

- The tag must be the version with a `v` in front, and the installer's name must end in
  `-setup.exe`. `npm run release` names it that way.
- Upload the setup file itself to the release. From 0.9.0 the app compares each download with the
  SHA-256 checksum GitHub shows for the file, and refuses one that differs or has none.
- The portable `.exe` can't replace itself. It shows the update with a **Download** button that
  opens the release page.
- The repository must stay public: the app reads releases without signing in to GitHub.
- Anyone who can publish releases on the repository can send an update to every installed copy.
  Keep the GitHub account safe, with two-factor sign-in.

## The setup window

`Checkpoint_<version>_x64-setup.exe` is a small window in Checkpoint's design (`installer/`)
that carries the standard Tauri installer and runs it silently. It installs to
`%LOCALAPPDATA%\Checkpoint` unless the person picks another folder, and makes Start menu and
desktop shortcuts. When an installed copy starts it to update (`/UPDATE`), it shows only the
update progress, and Checkpoint opens again when it's done.

The uninstall window is part of Checkpoint itself: `Checkpoint.exe --uninstall`, which
`src-tauri/installer-hooks.nsh` registers with Windows. It runs the standard `uninstall.exe`
silently. To work on its look, run `npm run dev` and open `http://localhost:1420/?uninstall`.

To work on its look in a browser, run `npm run dev:installer` and open `http://localhost:1430`
(add `?update` or `?fail` to see those screens).
