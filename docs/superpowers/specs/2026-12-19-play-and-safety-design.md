# Play button, play sessions and save-safety fixes

## Why

The goal: pick a save, play, quit, pick another, play, quit, and never lose
progress on any of them. Switching already stores the progress being left and
rolls back on failure. What confuses is what happens between switches: the app
sees the save folder change without knowing whether the game ran, and then asks
("Needs a look"). Separately, three things can cost progress or space without the
user noticing: restored files carry their old dates into cloud-sync decisions,
thinning can delete backups the user made by hand, and nothing re-checks a new
backup before older ones are removed.

## Goals

- One **Play** button on a game's page that starts the game with the save marked
  "Playing now", and stores the progress when the game closes.
- Checkpoint knows when a game ran, however it was started, while Checkpoint is
  open or in the tray. "Needs a look" is left only for files that changed while
  the game did not run (cloud sync, another PC).
- Restored and switched files look new to launchers' cloud sync.
- Automatic thinning never removes a backup made by hand, a pinned one, a safety
  copy within its 30 days, or the newest backup of any save.
- A new backup is read back and checked before older ones are removed.

Non-goals: new screens or layout (Play sits in the existing game page header);
the launcher, console mode or controller support; new save-finding methods;
wording changes outside the parts touched here.

Anti-goals: launching a game with the wrong save in its folder; storing a play
session into a save other than the one that was played; any thinning that runs
before the new backup is checked.

## Approaches

1. **Watch the game's install folder (chosen).** A session starts when a program
   inside the game's install folder is running and ends when none has run for 10
   seconds. Works for launcher links (where Steam, not Checkpoint, starts the game),
   for small launcher programs that start the real game and exit, and for games
   started outside Checkpoint. Built on the process check the app already has.
2. Wait on the process Checkpoint starts. Simple, but wrong for every launcher
   link and every game with a launcher program. Rejected.
3. Ask Steam and other launchers whether the game is running. Only Steam exposes
   it reliably (registry `Running`), so the others would still need approach 1.
   Steam's flag may be used as an extra signal; not required.

## Design

### Play

- Shown in the game page header when the game is installed. Launch by store:
  - Steam: `steam://rungameid/<appid>`
  - Epic: `com.epicgames.launcher://apps/<AppName>?action=launch&silent=true`
  - Ubisoft: `uplay://launch/<id>/0`
  - GOG, EA, Battle.net, games added by hand and games found in folders: the
    game's program.
  - Xbox / Game Pass: no Play button (their programs live in a protected folder
    and need the Store's own launch; left for the launcher work). If the install folder has more
    than one likely program, the user picks it once and the choice is remembered
    per game (settable again from the game page).
- **Before launching**, Checkpoint checks the save folder against the newest backup
  of "Playing now", comparing file contents (not dates):
  - matches: launch;
  - the game ran since that backup (a session was seen): store the files as
    progress in "Playing now", then launch;
  - changed while the game did not run: show the existing "Which save is this?"
    choice first, then launch;
  - no saves found yet (first play): launch.
- While the game runs: Play shows "Playing" (not clickable); Switch, Restore and
  Remove for this game are disabled with the reason "Close the game first".
- If no program from the install folder appears within 3 minutes of pressing Play,
  Play goes back to normal and Checkpoint keeps watching in the background, as for
  any game.

### Play sessions (any launch)

- While Checkpoint runs (window or tray) it checks running programs every 5 seconds
  when a session is open or Play was just pressed, otherwise every 60 seconds as now.
- A session is recorded per game: start time, end time. The newest one is kept with
  the game's save state (`slots.json`), replacing the current "played since switch"
  mark.
- **When a session ends**, Checkpoint stores the save folder into "Playing now" as
  an automatic backup, if anything changed, and shows "Progress saved to <save>".
  Then it thins (see below). If saving fails, the error shows as a toast and in
  Activity; nothing is thinned.
- "Needs a look" is raised only when the folder changed and no session was seen
  since the last backup of "Playing now".

### Dates on restored files

- Restore, switch and import write every file with the current time instead of its
  original date.
- After a restore or switch, Checkpoint records the save folder's state for that
  game, so the next check doesn't see the new dates as new progress.
- For Steam games whose saves Steam Cloud syncs (a `remotecache.vdf` exists for the
  app), the switch confirmation shows one line: "If Steam asks which files to keep,
  choose the ones on this PC."

### Thinning and checks

- Kinds: backups by hand and imports are never thinned. Pinned backups and safety
  copies within 30 days are never thinned (as now). The newest backup of each save
  is never thinned, whatever its kind.
- Automatic backups (scheduled, on focus, end of session, progress stored when
  switching away) per save: the newest N stay ("Automatic backups kept per save",
  default 5 for new installs; existing settings keep their number), plus the newest
  one of each day for the last 7 days. Others are removed. The weekly tier goes.
- After writing a backup, Checkpoint reads every file of it back from storage and
  checks its checksum. Only then does it thin that game. A failed check keeps every
  older backup and reports the error.
- "Back up now" when nothing changed since the newest backup of that save makes no
  backup and says "Nothing changed since the last backup".

## Calls I made (check these)

- Session end = 10 seconds with no program from the install folder running.
- Play waits 3 minutes for the game to appear.
- Default 5 automatic backups per save, plus one per day for a week; existing users
  keep their current number.
- GOG uses the game's program, not a Galaxy link (Galaxy links open the client
  page rather than starting the game).
- Games without an install folder (saves only) and Xbox games get no Play button.

## Left to the builder

Names, where session state lives in code, how the program picker looks within the
existing dialog style, and the exact poll scheduling.
