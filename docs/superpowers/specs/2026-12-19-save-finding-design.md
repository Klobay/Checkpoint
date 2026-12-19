# Finding saves — design

Step 4 of the plan agreed on 2026-12-19 (after safety fixes, Play and sessions, and simpler wording).

## Why

Checkpoint finds saves only through the Ludusavi database. A game the database doesn't know, or
whose saves sit in a folder Windows moved (OneDrive, a Saved Games folder on another drive), shows
"Not found yet" and is never backed up unless the user adds the folder by hand. The user wants
Checkpoint to find exactly where each game keeps its saves and, when it isn't sure, to show a short
list to confirm instead of guessing. Answers are remembered.

## Goals

- Use the real Windows folders for Documents, Saved Games and AppData.
- For Steam games, use Steam Cloud's own file list to find save folders the database misses.
- For games with no saves found, suggest folders found by name and by watching what changed while
  the game ran.
- Suggestions are confirmed by the user, one click each. Accepted and rejected answers persist.

## Non-goals

- Finding saves for games that already have save folders (no second guessing of the database).
- Registry saves, Xbox app saves, saves on other PCs.
- A background file watcher. Everything runs at scan time or when a session ends.

## Anti-goals

- Adding a folder silently from a name match or from what changed during play.
- Suggesting folders full of logs, caches, shader caches or crash dumps.
- Making scans noticeably slower: the extra work runs only for games with no saves found, and
  directory walks are bounded.

## Approaches considered

1. **Layers on top of the database (chosen).** Exact sources (Windows folders, Steam's list) apply
   automatically; guesses (names, what changed) become suggestions the user confirms. Keeps the
   database as the main source and only adds where it is silent.
2. **A full-disk index of save-like files.** Finds more, but slow, noisy and hard to explain.
3. **Only "Find my saves" during play.** Accurate but needs the game played first; doesn't help
   games the user hasn't opened since installing Checkpoint.

## Design

### 1. Windows folders

- `PathContext` gains `saved_games: Option<PathBuf>`.
- On Windows, `base_context` asks Windows through the known-folders API (`SHGetKnownFolderPath`
  for Documents, Saved Games, RoamingAppData, LocalAppData, LocalAppDataLow, Profile, Public,
  ProgramData), falling back to today's environment variables and registry reads when a call fails.
- `expand`: a template starting with `<home>/Saved Games` uses `saved_games` when it is set, and one
  starting with `<home>/Documents` uses `documents`. `templatize` maps those real folders back to
  the same templates, so backups stay portable between PCs.

### 2. Steam's file list (`remotecache.vdf`)

- For each Steam game (by `steam_id`) and each Steam user folder
  `<steam>/userdata/<user>/<appid>/remotecache.vdf`, parse the file with the existing VDF parser.
  Each child block whose name isn't a known header key (`ChangeNumber`, `ostype`) is a file entry
  with a `root` number.
- Locating a file, defensively:
  - `root` `0`: relative to `<steam>/userdata/<user>/<appid>/remote`.
  - A name starting with `%Token%` (`%WinMyDocuments%`, `%WinAppDataLocal%`,
    `%WinAppDataLocalLow%`, `%WinAppDataRoaming%`, `%WinSavedGames%`, `%GameInstall%`): relative
    to that folder.
  - Otherwise: try the base folders Documents, Saved Games, AppData Roaming/Local/LocalLow, the
    install folder and the remote folder, in that order.
  - A file counts as located only if it exists. If it exists under more than one base, it is
    ambiguous.
- Folders: the parent folder of each located file, merged so a folder inside another collapses to
  the outer one. A file lying directly in a base folder (Documents itself, AppData itself) is
  skipped: a whole base folder is never added or suggested.
- Located, unambiguous folders not already covered by a root are added to the game's save set
  automatically (as if the database listed them). Ambiguous ones become suggestions.
- This runs for every Steam game at scan time; it only adds folders.

### 3. Suggestions by name

Only for installed games with no saves found after layers 1–2.

- Search folders: Documents, Documents/My Games, Saved Games, AppData Roaming, Local and LocalLow.
  Look at folders up to two levels deep (`LocalLow/<Publisher>/<Game>`).
- A folder matches when its normalized name (`manifest::normalize_name`) equals the game's
  normalized title, its install folder name, or the file stem of a program in the install folder.
- Skip folders that hold no files, or only files from the noise list below.
- The manifest has no publisher, so publishers are covered by the two-level search instead.

### 4. Find my saves

- When a play session ends for a game that has no save folders, walk the same search folders plus
  the install folder (depth ≤ 6, at most 100,000 entries in total) and collect files whose modified
  time is within the session (start − 5 s to end + 30 s).
- Ignore noise: extensions `.log`, `.tmp`, `.dmp`, `.mdmp`, `.etl`, `.pdb`; folders named (any case)
  `logs`, `log`, `cache`, `caches`, `shadercache`, `shader_cache`, `gpucache`, `crashes`,
  `crashdumps`, `crashreports`, `temp`, `tmp`, `webcache`; and the folders `AppData/Local/Temp`,
  `AppData/Local/Microsoft`, `AppData/Roaming/Microsoft`, `AppData/Local/Packages`,
  `AppData/Local/D3DSCache`, `AppData/Local/NVIDIA`, `AppData/Local/AMD`, browser and launcher
  folders (Google, Mozilla, Steam, Epic, EpicGamesLauncher, GOG.com, Ubisoft Game Launcher,
  Discord, CrashDumps).
- Group changed files by the first folder under their search folder (the install folder is one
  group). Each group suggests the deepest folder holding all of its files; never a whole search
  folder. Rank groups by number of changed files, keep the top 3.
- The results are stored as suggestions and the session toast says "Checkpoint found where
  <title> saves. Check it on the game's page."
- Sessions already end with a backup attempt; for a game with no save folders that attempt finds
  nothing, so the order doesn't matter.

### 5. The confirm list

- `GameView` gains `suggestions: Vec<SaveSuggestion>` with `path`, `file_count`, `size`,
  `last_modified` and `reason` (`"steam"`, `"name"` or `"played"`), filled by the app.
- Suggestions are stored in `suggestions.json` in the app data folder (per game key), with a
  `rejected` list per game. A rejected path is never suggested again for that game.
- "Where are the saves?" row:
  - roots found: as today ("Found · N folders").
  - no roots, suggestions: status "Maybe found · check", opened by default the first time,
    listing up to 3 folders: path, "12 files · 3.4 MB · changed 2 h ago", the reason in plain words
    ("Steam Cloud syncs these files", "Named like the game", "Changed while you played"), and
    buttons **Use this folder** and **Not this one**.
  - no roots, no suggestions: "Not found yet", with the line "Press Play and Checkpoint watches
    where the game saves." when the game can be played.
- **Use this folder** adds the path to the game's added folders (the same list **Add folder**
  uses, `CustomGame.save_dirs`), removes the suggestion and rescans that game. **Not this one**
  moves it to `rejected`.

## Constraints

- Windows only for the known-folders call; other platforms keep today's behaviour (tests run on
  Linux).
- No new network access. No change to the backup format or the vault.
- Wording follows the plain-words table (save, backup, backups folder).
- Motion and look follow DESIGN.md (black and orange, 120–220 ms, reduced motion respected).

## Left to the builder

- Exact module layout (suggested: `crates/checkpoint-core/src/find/` with `known.rs`,
  `steam_cloud.rs`, `by_name.rs`, `changed.rs`, `suggestions.rs`).
- How suggestions merge when the same folder comes from two layers (keep one, best reason first:
  steam, played, name).
- Walk limits beyond the ones above.
