# Releasing Checkpoint

Installed copies of Checkpoint check for updates at
`https://github.com/Klobay/Checkpoint-releases/releases/latest/download/latest.json`.
The code repository is private, so releases are published to a separate **public**
repository that holds only installers. Each update is signed; the app checks the signature
before installing.

## One-time setup

1. **Create the public releases repository** `Klobay/Checkpoint-releases` on GitHub. It can be
   empty. Make sure it is **public**.

2. **Create the signing key** on your own PC, in the Checkpoint folder:

   ```bash
   npx tauri signer generate -w "%USERPROFILE%\.tauri\checkpoint.key"
   ```

   Choose a password when asked. This writes the private key to
   `%USERPROFILE%\.tauri\checkpoint.key` and the public key to `checkpoint.key.pub` next to
   it. Keep the private key and password safe: if you lose them, installed copies can't
   accept new updates until you reinstall them by hand.

3. **Create a token** that can publish releases to the releases repository:
   GitHub › Settings › Developer settings › Fine-grained tokens › Generate new token.
   Repository access: only `Klobay/Checkpoint-releases`. Permissions: Contents, read and write.

4. **Add these to the code repository** (`Klobay/Checkpoint` › Settings › Secrets and variables › Actions):

   | Kind | Name | Value |
   |---|---|---|
   | Secret | `TAURI_SIGNING_PRIVATE_KEY` | The whole contents of `checkpoint.key` |
   | Secret | `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | The password from step 2 |
   | Secret | `RELEASES_TOKEN` | The token from step 3 |
   | Variable | `UPDATER_PUBKEY` | The whole contents of `checkpoint.key.pub` |

## Each release

1. Raise the version in **all three** places, e.g. to `0.2.0`:
   - `src-tauri/tauri.conf.json` (`version`);
   - `Cargo.toml` (`[workspace.package] version`);
   - `package.json` (`version`).
2. Commit, then tag and push the tag:

   ```bash
   git tag v0.2.0
   ```

   ```bash
   git push origin v0.2.0
   ```

3. The **release** workflow builds the signed installers and publishes them, with
   `latest.json`, as release `v0.2.0` in `Klobay/Checkpoint-releases`. It stops early with a
   clear message if the tag and version don't match or a secret is missing.

Within a day (or when the user clicks **Check for updates**), installed copies show an orange
dot with the new version on **Settings** and offer **Install and restart** in Settings › About.

Builds made any other way (`npm run tauri dev`, the regular CI build) don't contain the public
key, so their **Check for updates** button says updates aren't set up in that build.
