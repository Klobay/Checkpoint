# Save slots: several named saves per game, one click to switch

Status: approved by the user on 2026-12-18.

## Why

Players keep more than one save for the same game, for example an Elden Ring save near the end
and one from the middle. Today Checkpoint keeps a history of backups, but it doesn't know which
save is in the game's folder. Switching goes through the four-step restore wizard, and automatic
backups pile up as new versions instead of updating the save being played. The user wants to:

- keep several named saves per game, and rename them;
- switch between them in one step while the game is closed;
- have the save they are playing update automatically when the game saves, checked every time the
  app opens;
- have every file come back exactly as it was;
- have this work for every game, not only Elden Ring.

## Goals

- Every game has a list of **saves**. Exactly one is marked **Playing now**.
- The first save is created automatically from what is in the game's save folder and is called
  **Main save**. Existing backups belong to it.
- **Add save**:
  - from the current progress (a copy under a new name);
  - from files or a folder on this PC, such as a manual copy of `ER0000.sl2`;
  - from a `.checkpoint` file.
- **Rename** and **delete** a save. The save marked Playing now can't be deleted.
- **Switch**:
  1. Refuse while the game is running.
  2. Store the current progress in the save being left.
  3. Make the save folder exactly match the chosen save: write its files, and remove files that
     belong to the game's save set but not to the chosen save.
  4. Mark the chosen save Playing now.
  - Undo switches back.
  - If writing fails part-way, put the previous save back.
- **Automatic updates**: when the app opens, when its window is brought back from the tray, and
  on the schedule, games whose saves changed are backed up into the save that is Playing now.
  Older states stay as that save's history, keeping the newest 10 unpinned per save.
- A game that is running is not backed up automatically. Its files may be mid-write; the next
  check picks them up.

## Non-goals

- Swapping one character or slot inside a game's own save file, such as one of the Elden Ring
  characters inside `ER0000.sl2`. That needs editing each game's file format and risks corrupting
  it. A Checkpoint save is always the whole set of save files.
- Changing anything inside a save file.

## Anti-goals

- A switch that loses the progress being left. The progress is always backed up first.
- Deleting files that aren't part of the game's save set. Removal is limited to files that the
  game's save locations matched in the scan made just before the switch, and those files were
  just backed up.

## Approaches

1. **Slots built on the existing vault (chosen).** Each backup gets a `slot` id. A slot's
   current state is its newest backup, and older backups are its history. `slots.json` in the
   vault holds slot names and which slot is active. Archives also carry the slot id and name, so
   the vault can be rebuilt. This reuses archives, hashing, atomic writes and retention.
2. Separate live copies of each slot as plain folders. This makes switching simple, but it
   duplicates the archive logic, has no history, and isn't portable.
3. Only make restore faster, with no idea of an active save. This can't update the save being
   played, which is the main ask.

## How it works for every game

The save set comes from the game's known save locations (the Ludusavi data) or from folders the
user added, so it is the same for every game. Switching replaces the whole save set. Games that
keep several characters in one file switch all of them together. Games with one file per slot
switch the whole folder.

Running check: the app looks for a process whose program file is inside the game's install
folder. For a game added by hand without an install folder, the confirmation asks the user to
close the game first.

Steam Cloud: after a switch, Steam sees newer local files and uploads them. If Steam reports a
cloud conflict, choose the local files. The switch confirmation for Steam games says so.

## Left to the builder

The exact layout of the Saves panel, wording, the file-to-folder mapping heuristics for "add from
files", and how running programs are detected on Windows.

## Addendum: cloud-save safeguards and plain-language errors (approved 2026-12-18)

Why: launchers (Steam, Epic, GOG, Ubisoft, EA) sync saves when a game starts. If you play on two
devices and pick the cloud copy in a sync conflict right after a switch, the folder no longer holds
the save Checkpoint marked Playing now. The next automatic check must not store that under the
wrong name. Xbox app saves live in containers that the Xbox app syncs itself, so swapping files
there is unsafe.

1. **Recognise the save in the folder.** Before an automatic backup, compare the folder with each
   save's newest backup by file content (SHA-256 over the same files at the same paths).
   - Exact match with another save: move Playing now to it and back nothing up.
   - Exact match with the active save (only timestamps changed): do nothing.
2. **Changes that didn't come from playing.** A switch leaves a mark on the game: when it happened,
   which save, and whether the game has been played since.
   - Ways the game counts as played: Checkpoint saw its program running (checked every minute
     while the app runs), or, for Steam games, Steam's `LastPlayed` time for the app is after the
     switch.
   - If the folder holds new content (matching no save) and the game hasn't been played since the
     switch, Checkpoint doesn't store it. The game shows **Needs a look**, and the user picks which
     save the files belong to, or keeps them as a new save.
   - The mark clears after the first automatic backup following real play, or when the user
     answers.
   - Limit: for a non-Steam game played while Checkpoint was closed, the first check after a switch
     asks once. Answering takes one click.
3. **Xbox app games:** switching is off. Adding saves, backup and restore still work, and the panel
   says why.
4. **Steam tip:** the switch confirmation for Steam games adds: "If you also play on another PC or
   Steam Deck, let it sync first."
5. **Plain-language errors:** every error the user sees says what happened and what to do, in one
   or two short sentences. Operating-system and file errors are translated: access denied, file in
   use, disk full, missing file or drive, damaged archive, no internet. The technical text stays
   available in Activity.
