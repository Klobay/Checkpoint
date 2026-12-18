# Checkpoint

A Windows desktop app that backs up and restores video game saves.

Checkpoint finds the games on your PC, works out where each one keeps its saves, and copies
those saves into a vault of versioned backups. Any backup can be exported as a single
`.checkpoint` file and restored on another PC. Before a restore writes anything, Checkpoint
shows every file it will change and saves a safety copy of your current saves.

## What it does

- **Finds your games.** It reads the Steam, Epic Games and GOG Galaxy libraries, the Windows
  list of installed programs, and common game folders on every drive. You can add your own
  game folders in Settings.
- **Finds the saves.** Save locations come from the [Ludusavi manifest](https://github.com/mtkennerly/ludusavi-manifest),
  which covers about 21,000 games. A copy ships inside the app and is refreshed once a week.
  Saves are found even for games that are no longer installed.
- **Lets you add games by hand.** If a game isn't detected, add it and choose its save folders.
  Typing a name suggests matching known games, so the backups link to the right game.
- **Keeps versions.** Each backup is a new version. You can label versions, pin the ones you
  want to keep, and choose how many unpinned versions to keep per game (10 by default).
- **Backs up on a schedule.** While the app or its tray icon is running, games whose saves
  changed are backed up every few hours (every 6 hours by default).
- **Moves saves between PCs.** Export a version as a `.checkpoint` file. On the other PC, open
  the file or drop it on the Import screen. Checkpoint identifies the game, checks whether
  it is installed, finds the save folder and walks you through the restore.
- **Restores safely.** Every file is checked against its SHA-256 hash before it is written.
  Files are written one at a time and each write is atomic. Anything that would be replaced
  is first copied to the vault as a safety backup kept for 30 days. A restore can be undone.

## The `.checkpoint` format

A `.checkpoint` file is a zip archive:

```
manifest.json          game, source PC, date, label, save roots, file list with SHA-256 hashes
files/<root>/<path>    the save files, grouped by save root
```

Save roots are stored as templates such as `<winAppData>/Game/Saves`, not as absolute paths,
so an archive made on one PC restores correctly on a PC with a different user name or drive
layout. Paths inside an archive are validated: an entry that tries to leave its save folder
is rejected.

## Where things are kept

| What | Where |
| --- | --- |
| Vault (backups) | `Documents\Checkpoint\Vault` by default; change it in Settings |
| Settings, added games, activity log, cached covers | `%APPDATA%\app.checkpoint.desktop` |

Each game's backups are in their own folder in the vault. Each backup is a normal `.checkpoint`
file, so you can copy the vault anywhere. If the vault's `index.json` is lost, Checkpoint
rebuilds it from the archives.

## Keyboard

| Keys | Action |
| --- | --- |
| `Ctrl+1` to `Ctrl+5` | Library, Vault, Import, Activity, Settings |
| `←` `→`, `Home` `End`, `PgUp` `PgDn` | Move through the game carousel |
| `Enter` | Back up the selected game |
| `/` or `Ctrl+K` | Search games |

## Building

Requirements: Rust (stable), Node.js 22, and on Windows the WebView2 runtime (included with
Windows 10 and 11).

```bash
npm ci
```

```bash
npm run tauri dev
```

```bash
npm run tauri build
```

The installers are written to `target/release/bundle/nsis` and `target/release/bundle/msi`.

To work on the interface in a normal browser, run `npm run dev` and open
`http://localhost:1420`. Outside the app window the UI uses built-in sample data
(`src/api/mock.ts`), so no Rust build is needed.

### Tests

```bash
cargo test --workspace
```

```bash
npm test
```

The game detection, archive, vault and restore code lives in `crates/checkpoint-core` and has
no Tauri dependency. Its tests use a fake registry and file system, so they also run on Linux.

### Updating the bundled save database

```bash
cargo run -p checkpoint-core --bin slim-manifest -- <path to ludusavi manifest.yaml> src-tauri/resources/manifest.slim.json.gz
```

This keeps only the Windows save locations and writes the compressed file that is embedded in
the app.

## Project layout

```
crates/checkpoint-core/   detection, save paths, archives, vault, restore (pure Rust)
src-tauri/                Tauri shell: commands, scheduler, tray, cover art, manifest updates
src/                      React interface
docs/superpowers/         design spec and implementation plan
DESIGN.md                 visual design reference
```

## Status

Detection of Steam, Epic, GOG, installed programs and game folders is tested against fixtures
that copy the real file and registry layouts. It has not yet been tested across a wide range of
real Windows PCs, so please report games that are missed or saves found in the wrong place.

Third-party credits are listed in [THIRD_PARTY.md](THIRD_PARTY.md).
