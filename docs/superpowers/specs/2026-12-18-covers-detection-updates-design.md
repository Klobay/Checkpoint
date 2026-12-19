# Covers, install detection, backup files, History, updates and removing games

## Why

Testing on a real PC showed that:

- most games have no cover;
- the Library puts many games in the wrong group;
- the Backup page and the Vault blur together;
- the app has no way to update itself.

The user also wants to remove games they don't care about. Unless marked "my call", everything below was agreed in conversation. The user handed over the how ("do what you gotta do yourself").

## Goals

1. **Covers for every game we can find.**
   - Look covers up online by the game's launcher ID and, failing that, by its name.
   - Newer Steam games must work too. Their artwork moved to hashed asset URLs.
   - The user can pick their own image for any game.
2. **"Installed" means installed.**
   - A folder with only leftover files (saves, configs, logs) is not an install.
   - Games installed through EA app and Ubisoft Connect must be found.
   - Examples from the user's PC:
     - shown as installed but not installed: Assassin's Creed Odyssey and Origins, Batman: Arkham Origins, Battlefield.
     - shown as not installed but installed: The Last of Us Part II, FIFA 23, It Takes Two.
3. **The Backup page writes one `.checkpoint` file to a place the user picks before backing up.**
   - Import can open that file and restore games from it.
4. **"Vault" becomes "History"**, the copies Checkpoint keeps by itself. This explains its role.
5. **Save database:** updates quietly at every launch. The button reads "Check for database updates".
6. **App updates (About):**
   - a "Check for updates" button;
   - a "Check for updates automatically" toggle;
   - when an update is waiting: an orange dot with the new version on the Settings item in the sidebar and in About, plus an install button.
7. **Remove a game from its page.**
   - Press and hold a delete button. It then turns into a small window with two choices:
     - **Remove:** a later scan can bring the game back.
     - **Remove permanently:** scans and database updates never add it again; only adding it by hand does.
   - Saves and backups are never touched.

## Non-goals

- No account-based cover services (SteamGridDB, IGDB): they need API keys.
- No in-app editor for which cover a search picked. The user can always choose an image file instead.
- No change to the per-game archive format: bundles wrap it.

## Anti-goals

- Never send anything but a game's name or store ID to cover services.
- Never delete save files or backups when removing a game.
- A failed or offline cover lookup must not slow the Library or show errors. It quietly falls back to the monogram.

## Approaches considered

### Covers

- **(a) Steam store API plus GOG catalog, no key** (chosen).
- **(b) SteamGridDB:** best coverage, but needs each user's API key.
- **(c) Scrape the Steam store page:** fragile.

### Update hosting

- **(a) Public `Klobay/Checkpoint-releases` repo holding only installers** (chosen; the code stays private).
- **(b) Make the code repo public.**
- **(c) Self-hosted JSON:** needs a server.

### Backup file

- **(a) One bundle file holding each game's archive plus settings** (chosen: the user asked for "a .checkpoint file").
- **(b) One file per game into a folder.**

## Design

### Covers

Order, first hit wins. Results are cached in `art-cache/`, including "nothing found" markers. Those markers expire after 7 days, so new store pages get picked up.

1. **User-chosen image:** copied into `art-cache/custom/<slug>.<ext>`.
2. **Local Steam library cache:** already exists.
3. **Steam app ID** (from the launcher or the save database):
   - `api.steampowered.com/IStoreBrowseService/GetItems/v1` with `include_assets`.
   - Then `shared.akamai.steamstatic.com/store_item_assets/<asset_url_format>` with `library_capsule_2x` or `library_capsule`.
   - Falls back to the old `cdn.cloudflare.steamstatic.com/steam/apps/<id>/library_600x900_2x.jpg`.
4. **No Steam ID:** `store.steampowered.com/api/storesearch?term=<title>`.
   - Pick the result whose normalized name equals the title. Failing that, take the first result whose name contains the whole title.
   - Then do step 3 with that ID.
5. **GOG:** `catalog.gog.com/v1/catalog?query=like:<title>` with the same name check; use `coverVertical`.

Settings:

- **Artwork** section description: "Covers are looked up online by game name and launcher."
- **Toggle:** "Find missing covers online".
- **Hint:** "Only the game's name or store ID is sent. Games without a cover show their initials."
- **Game page:** "Change cover…" (image file) and "Use the found cover" (removes the custom one).

### Install detection

A folder counts as an install only if it holds a program:

- at least one `.exe` within 3 levels;
- ignoring uninstallers, crash handlers, redistributables and `__Installer`, `_CommonRedist`, `Redist`, `Support` folders.

Per source:

- **Steam:** also requires `StateFlags & 4` (fully installed) and the install folder to exist.
- **Epic, GOG, installed apps:** also require a program in the folder.
- **Ubisoft Connect:** new source, `HKLM\SOFTWARE\WOW6432Node\Ubisoft\Launcher\Installs\<id>\InstallDir`.
- **Installed-apps entries:**
  - match by folder name, then by display name against the database (trademark signs removed);
  - EA entries keep the EA label.
- **Folder scan:**
  - adds `Program Files\EA Games`, `Program Files (x86)\Origin Games`, `EA Games`, `Origin Games`, `Ubisoft Games` and `Program Files\Ubisoft\...\games` to the per-drive list;
  - labels results by the launcher the folder belongs to (`steamapps\common` → Steam, `Epic Games` → Epic, `GOG` → GOG, `EA Games`/`Origin Games` → EA, `Ubisoft` → Ubisoft, `XboxGames` → Xbox), otherwise "Other".

The library group label for `other` changes from "Installed" to "Other".

Each scan writes `scan-report.txt` in the data folder. It lists every candidate, its source, and why it was kept or skipped. Settings › Library gets "Open scan report", so the next round of fixes can be checked against the user's PC.

### Backup file

The Backup page gets a **Save to** row above the action bar:

- The default file name is `Checkpoint backup YYYY-MM-DD.checkpoint`, in the last folder used (default `Documents\Checkpoint\Backups`).
- "Change…" opens a save dialog; the choice is remembered in settings (`backupDir`).

Clicking back up:

1. Backs up each chosen game into History (as now, so statuses stay right).
2. Writes the bundle.

The bundle is a zip:

- `bundle.json`: format, created time, machine, and the game list with key, title and file name.
- Each game's archive stored as-is under `games/<slug>.checkpoint`.
- `settings.json` when settings are included.

`.partial` is renamed into place only when complete.

Import accepts both kinds:

- A per-game archive works as before.
- A bundle lists its games. Each has a "Restore" button that extracts that game's archive to the temp folder and opens the existing restore wizard. "Restore settings" applies the settings copy.
- Picked "Import to History" adds every game to History.

### History (was Vault)

Renamed in every visible string:

- sidebar, page title, Settings ("History folder"), toasts, README, DESIGN.md.

The page subtitle is "Every copy Checkpoint has kept on this PC: scheduled backups, backups you made, and safety copies taken before a restore." Code identifiers stay `vault`.

### Save database

- `manifest_update::update` runs at launch without the 7-day rule, using the stored ETag so an unchanged list costs one small request.
- The Settings button is renamed "Check for database updates".

### App updates

- `tauri-plugin-updater` plus `tauri-plugin-process`.
- The endpoint is `https://github.com/Klobay/Checkpoint-releases/releases/latest/download/latest.json`.
- The public key is supplied at release build time (`--config`). A build without it reports "Updates aren't set up in this build" instead of failing.
- New setting `autoUpdateCheck` (default on): checks 5 s after launch and every 24 h.
- Store state `update: {version, notes} | null`.
- **Sidebar:** the Settings item shows a 6 px orange dot (one soft pulse every 4 s; static with reduced motion) and the version, e.g. `v1.1.0`.
- **Settings › About:**
  - current version;
  - "Check for updates" (ProgressButton);
  - the switch "Check for updates automatically";
  - when an update waits: the same dot, "Version 1.1.0 is ready", and "Install and restart" (download progress, then relaunch).
- Release workflow `release.yml` on `v*` tags:
  - builds with `TAURI_SIGNING_PRIVATE_KEY`(+`_PASSWORD`) secrets and the `UPDATER_PUBKEY` variable;
  - publishes to `Klobay/Checkpoint-releases` with a `RELEASES_TOKEN` secret via `tauri-apps/tauri-action`.
- `docs/RELEASING.md` gives the one-time steps.

### Removing a game

The game page header gets a **Remove** icon button.

**Hold:**
- Pointer or Enter/Space held for 900 ms fills it.
- Releasing early un-fills (150 ms).
- With reduced motion, a click opens the window directly.

**The window:**
- The button morphs (shared layout, 220 ms) into a small anchored dialog. It is focus-trapped; Esc closes it and morphs back.
- Text: "Remove {title} from Checkpoint? Your save files and backups stay where they are."
- **Remove:** "It comes back if a later scan finds it."
- **Remove permanently:** "Scans and save-database updates will never add it again. Add it by hand to bring it back."
- Cancel.

**Storage:**
- `removed.json`: `{key, title, permanent, at}`.
- Scan results and the Library leave out permanent entries, including history-only entries.
- Non-permanent entries are kept out until the next full scan, then the record is deleted.
- Adding a game by hand with the same key clears its record.
- Hand-added games are deleted from `custom-games` on either kind of removal.
- Settings › Library › "Removed games" lists the records, each with "Bring back".

## Left to the builder

- Motion details within DESIGN.md (120–220 ms, origin-aware).
- Exact mock data.
- Exact wording of toasts that follow the patterns already in the app.
