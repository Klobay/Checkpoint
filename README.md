# Checkpoint

A Windows desktop app that backs up and restores video game saves.

Checkpoint finds the games on your PC, works out where each one keeps its saves, and copies
those saves into a history of versioned backups. Any backup can be exported as a single
`.checkpoint` file and restored on another PC. Before a restore writes anything, Checkpoint
shows every file it will change and saves a safety copy of your current saves.

## What it does

The sidebar holds the sections (Library, History, Backup, Import, Activity) and Settings. The Library shows
every game as a cover, with your launchers as tags above them (Steam, Epic Games, Added by you…);
click a cover to open the game's page with its saves, launcher and save locations. Games that need
a backup, a restore or an answer from you appear under the bell at the top right.

- **Finds your games.** It reads the Steam, Epic Games, GOG Galaxy and Ubisoft Connect libraries,
  the Windows list of installed programs, and common game folders on every drive. You can add your
  own game folders in Settings. A game counts as installed only when its folder holds the game's
  program; a folder left behind after uninstalling (settings, mods, a redistributable) doesn't
  count, and a Steam game counts only once Steam has finished installing it. **Settings › Show scan
  report** lists every game found, where, and why it counts as installed or not.
- **Shows a cover for every game.** Covers come from the Steam library on your PC, then from Steam's
  store by app ID or by name, then from GOG. Only the game's name or store ID is sent. On a game's
  page, **Change cover…** uses an image of your own. Turn this off in Settings › Artwork.
- **Finds the saves.** Save locations come from the [Ludusavi manifest](https://github.com/mtkennerly/ludusavi-manifest),
  which covers about 21,000 games. A copy ships inside the app and is updated every time the app starts.
  Saves are found even for games that are no longer installed.
- **Lets you add games by hand.** If a game isn't detected, add it and choose its save folders.
  Typing a name suggests matching known games, so the backups link to the right game.
- **Backs up many games at once.** The Backup page lists every game. Tick games one by one,
  tick a whole launcher with its tag and **Select all**, or show only the games that changed.
  Games that changed since their last backup start ticked. Turn on **Include Checkpoint settings**
  to save your settings and the games you added by hand into history too (the last 10 are kept);
  **Restore…** puts them back on a new PC. One game failing doesn't stop the rest: the page lists
  what went wrong and keeps that game ticked so you can try again.

  Each run also writes one backup file, such as `Checkpoint backup 2026-12-18.checkpoint`, to the
  folder shown under **Save to** (Documents\Checkpoint\Backups by default). Copy that file to another
  PC and open it: the Import page lists the games inside and restores them one by one.
- **History is the backup store.** Every backup, by hand, on a schedule or from the Backup page,
  becomes a version in History. History is what you restore from; the backup file is a copy of the
  latest versions to carry elsewhere.
- **Removes games you don't want.** On a game's page, press and hold **Remove**. **Remove** hides
  the game until it is reinstalled or its saves change. **Remove permanently** hides it for good:
  scans and database updates never bring it back. Adding the game by hand brings it back, and
  Settings › Removed games lists them all with **Bring back**. Backups are kept either way.
- **Keeps versions.** Each backup is a new version. You can label versions, pin the ones you
  want to keep, and choose how many unpinned versions to keep per save (10 by default).
- **Keeps several saves per game and switches between them.** Each game has a list of named
  saves, such as "Endgame" and "Mid-game". The one in the game's folder is marked
  **Playing now**. Choose **Switch** on another save and Checkpoint:
  1. checks that the game is closed;
  2. stores your current progress in the save you are leaving;
  3. puts the chosen save's files back exactly as they were, removing save files that belong only
     to the other save.

  **Undo** switches back. Add a save from save files you kept somewhere (for example a copied
  `ER0000.sl2`), from a copy of your current progress, or from a `.checkpoint` file. Click a save's
  name to rename it.

  A Checkpoint save is always the game's whole set of save files. Games that keep several
  characters in one file, like Elden Ring, switch all of those characters together.
- **Plays games with the right save.** **Play** on a game's page starts the game with the save
  marked Playing now in its folder: Steam, Epic and Ubisoft games through their launcher, other
  games by their program (if the folder has several, you pick one once). Before starting, it keeps
  any progress already in the folder. While the game runs, Restore, Switch and Remove wait until
  it closes.
- **Stores progress when a game closes.** While Checkpoint or its tray icon is running, it notices
  when a program from a game's install folder runs, however the game was started. About 10 seconds
  after the game closes, the new progress is backed up into the save marked Playing now and
  Checkpoint says "Progress saved to" that save.
- **Updates the save you are playing.** Each time Checkpoint opens or its window comes back to the
  front, it checks for new progress and backs it up into the save marked Playing now. Older states
  stay in that save's history. Games that are running are skipped until they close. **Back up now**
  makes no new version when nothing changed since the last one.
- **Works with cloud saves.** Steam Cloud and other launchers may change the save folder after a
  switch, for example when you also play on another PC or a Steam Deck. Before storing anything in
  the save marked Playing now, Checkpoint checks what the folder holds:
  - if it is exactly one of your other saves, that save is marked Playing now;
  - if the files changed but the game hasn't run since the switch, the game is marked
    **Needs a look** and Checkpoint asks which save the files belong to (or keeps them as a new
    save). Nothing is overwritten while it waits.

  Checkpoint learns that a game ran by seeing its program while the app is open, and, for Steam
  games, from Steam's own record. A game that isn't on Steam and was played while Checkpoint was
  closed gets the question once after a switch. Restored and switched files get today's date, so
  launchers' cloud sync treats them as the newest copy. If you play on more than one device, let
  the other one sync first; if Steam asks which files to keep, choose the ones on this PC.

  Xbox app games keep their saves in a protected store, so switching isn't offered for them.
  Backups and restores still work.
- **Updates itself.** Settings › About checks for a new version of Checkpoint (automatically once a
  day unless you turn it off). When one is waiting, an orange dot and its version number appear on
  Settings and in About; **Install and restart** downloads the new installer from GitHub and runs it. Publishing releases is described
  in [docs/RELEASING.md](docs/RELEASING.md).
- **Explains problems.** Every error says what happened and what to do, such as closing the game
  or freeing space. The technical message is kept in Activity.
- **Backs up on a schedule.** While the app or its tray icon is running, games whose saves
  changed are backed up every few hours (every 6 hours by default).
- **Moves saves between PCs.** Export a version as a `.checkpoint` file. On the other PC, open
  the file or drop it on the Import screen. Checkpoint identifies the game, checks whether
  it is installed, finds the save folder and walks you through the restore.
- **Restores safely.** Every file is checked against its SHA-256 hash before it is written.
  Files are written one at a time and each write is atomic. Anything that would be replaced
  is first copied to history as a safety backup kept for 30 days. A restore can be undone.

## The `.checkpoint` format

A `.checkpoint` file holds either one game's backup or a backup file from the Backup page.
One game's backup is a zip archive:

```
manifest.json          game, source PC, date, label, save roots, file list with SHA-256 hashes
files/<root>/<path>    the save files, grouped by save root
```

Save roots are stored as templates such as `<winAppData>/Game/Saves`, not as absolute paths,
so an archive made on one PC restores correctly on a PC with a different user name or drive
layout. Paths inside an archive are validated: an entry that tries to leave its save folder
is rejected.

A backup file from the Backup page is a zip archive of those:

```
bundle.json            source PC, date, and the games inside
games/<game>.checkpoint  one game's backup, as above
settings.json          Checkpoint's settings and added games (when included)
```

## Where things are kept

| What | Where |
| --- | --- |
| History (every backup version) | `Documents\Checkpoint\Vault` by default; change it in Settings |
| Settings, added games, removed games, activity log, covers, scan report | `%APPDATA%\app.checkpoint.desktop` |
| Backup files from the Backup page | `Documents\Checkpoint\Backups` by default; choose under **Save to** |
| Copies of your settings and added games (Backup page) | `_checkpoint` folder in the history folder |

Each game's versions are in their own folder in the history folder. A file that didn't change
between versions is kept only once, in the `objects` folder, so a version only takes the space of
what changed. To move or copy the history, take the whole folder, `objects` included. To take a
single version elsewhere, use **Export** on it: that makes a complete `.checkpoint` file that opens
on any PC. If `index.json` is lost, Checkpoint rebuilds it from the versions.

Backups you make yourself and imported ones are never removed automatically, and neither are
pinned versions, safety copies (for 30 days) or the newest version of each save. Of the automatic
backups, each save keeps the newest ones (5 by default, set in Settings) plus one a day for the last
week. Before anything is removed, Checkpoint reads the newest version back and checks every file; if
that check fails, it keeps everything and says so in Activity.
**Free up space** in Settings › History applies this to every game at once and shows what each game
takes. Histories made by earlier versions of Checkpoint are converted to this layout in the
background the first time the new version starts.

## Keyboard

| Keys | Action |
| --- | --- |
| `Ctrl+1` to `Ctrl+6` | Library, History, Backup, Import, Activity, Settings |
| Arrow keys, `Home` `End` | Move between games in the Library |
| `Enter` | Open the selected game |
| `Esc` or `Backspace` | Leave a game's page |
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

The standard installers are written to `target/release/bundle/nsis` and `target/release/bundle/msi`, and the
portable app is `target/release/checkpoint.exe`. To publish a release that installed copies
update to, use `npm run release` as described in [docs/RELEASING.md](docs/RELEASING.md).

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
installer/                Checkpoint's setup window (installs and updates the app)
scripts/                  set-version and release
docs/superpowers/         design spec and implementation plan
DESIGN.md                 visual design reference
```

## Status

Detection of Steam, Epic, GOG, installed programs and game folders is tested against fixtures
that copy the real file and registry layouts. It has not yet been tested across a wide range of
real Windows PCs, so please report games that are missed or saves found in the wrong place.

Third-party credits are listed in [THIRD_PARTY.md](THIRD_PARTY.md).
