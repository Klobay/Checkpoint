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
