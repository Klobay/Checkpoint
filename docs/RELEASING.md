# Releasing Checkpoint

Installed copies of Checkpoint ask GitHub for the newest release of `Klobay/Checkpoint`. If its
tag (such as `v0.2.0`) is newer than the app, they show an orange dot with the version on
**Settings**, and **Install and restart** in Settings › About downloads the release's
`-setup.exe` and runs it.

## Each release

1. Set the new version:

   ```bash
   npm run set-version -- 0.2.0
   ```

2. Build:

   ```bash
   npm run release
   ```

   It puts 2 files in `release\v0.2.0`: `Checkpoint_0.2.0_x64-setup.exe` and
   `Checkpoint_0.2.0_x64_portable.exe`.

3. Upload them: open https://github.com/Klobay/Checkpoint/releases/new, type the tag `v0.2.0`
   and choose **Create new tag**, write what changed in the description (the app shows it next to
   the update), drag in the 2 files, and click **Publish release**.

Installed copies find the update within a day, or at once with **Check for updates**.
Don't tick **Set as a pre-release**: the app only looks at the latest full release.

Commit the version change whenever you like (`git commit -am "Release 0.2.0"`, then `git push`).

## Notes

- The tag must be the version with a `v` in front, and the installer's name must end in
  `-setup.exe`. `npm run release` names it that way.
- The portable `.exe` can't replace itself. It shows the update with a **Download** button that
  opens the release page.
- The repository must stay public: the app reads releases without signing in to GitHub.
- Anyone who can publish releases on the repository can send an update to every installed copy.
  Keep the GitHub account safe, with two-factor sign-in.
