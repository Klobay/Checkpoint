# Releasing Checkpoint

Releases are built on your PC and uploaded to GitHub by hand. Installed copies of Checkpoint read
`latest.json` from the newest release on `https://github.com/Klobay/Checkpoint/releases` and
offer the update in Settings › About, with an orange dot on **Settings**.

## Once

Make the signing key. The app installs only updates signed with it, so nobody else can send your
users a fake update.

```bash
npx tauri signer generate --ci -w "%USERPROFILE%\.tauri\checkpoint.key"
```

`--ci` makes a key without a password. Keep `checkpoint.key` safe and never upload it: anyone
with it could sign updates as you. If you lose it, people have to reinstall by hand to get later
updates.

## Each release

1. Set the new version:

   ```bash
   npm run set-version -- 0.2.0
   ```

2. Build. Put what changed in quotes; users see it next to the update:

   ```bash
   npm run release -- "Covers for more games and a clearer Installed tab"
   ```

   It builds (asking for the key's password only if it has one) and puts 3 files in `release\v0.2.0`:
   `Checkpoint_0.2.0_x64-setup.exe`, `Checkpoint_0.2.0_x64_portable.exe` and `latest.json`.

3. Upload them: open https://github.com/Klobay/Checkpoint/releases/new, type the tag
   `v0.2.0` and choose **Create new tag**, drag in the 3 files, and click **Publish release**.

Installed copies find the update within a day, or at once with **Check for updates**.
Don't tick **Set as a pre-release**: the app only looks at the latest full release.

Commit the version change whenever you like (`git commit -am "Release 0.2.0"`, then `git push`).

## Notes

- Copies built with plain `npm run tauri build` don't contain the key, so they can't update
  themselves. Install a copy made by `npm run release` once; it updates from then on.
- The portable `.exe` can't replace itself. It shows the update with a **Download** button that
  opens the release page.
- The repository must stay public: the app downloads updates without signing in to GitHub.
