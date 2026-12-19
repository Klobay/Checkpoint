# Simpler wording and fewer screens

## Why

The user's words: the save settings and everything around them confuse even the person who
came up with the idea. They want no new design. They want clearer wording and less in the way:
- fewer screens competing with the Library;
- backups tucked inside each save;
- save locations folded under "Where are the saves?";
- plain words instead of vault, slot, root or review.

Approved as step 3 of the plan given before the Play work ("Start wording step").

## Design

- **Sidebar:** Library, plus Settings at the bottom. History, Backup, Import and Activity leave the sidebar.
- **History screen** goes away. Every backup is reached from its game's page: each save card has
  "Show history" (renamed "Earlier backups"), with restore, label, keep forever, export and delete.
  Games known only from their backups are already in the Library.
- **Settings → "Move to another PC"** (first section):
  - "Make a backup file…" opens the Backup screen;
  - "Open a backup file…" opens the Import screen.
- **Settings → "Activity"** link opens the Activity screen.
- Backup, Import and Activity keep their screens and get a "Settings" back link. Opening a
  `.checkpoint` file still goes straight to Import.
- **Keys:** Ctrl+1 Library, Ctrl+2 Settings.
- **Words** (everything the user reads, front end and messages from the app):

  | Now | New |
  |---|---|
  | version(s) | backup(s) |
  | History (the store) / vault | Backups / backups folder |
  | Needs a look | Which save is this? |
  | safety copy | backup made before the restore |
  | Pin / Pinned / Unpin | Keep forever / Kept forever / Stop keeping |
  | Show history | Earlier backups |

- **Game page:** "Save location" becomes one row, "Where are the saves?", with a status:
  - "Found · N folders" or "Not found yet";
  - it opens to show the folders as now.

## Not changing

- How backups are stored, folder names on disk (`Vault`), file formats, the look, and motion.
- Internal names in code (`vault`, `slot`, `pinned`) stay as they are.
