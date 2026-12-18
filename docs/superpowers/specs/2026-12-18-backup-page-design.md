# Backup page — short design

## Intent

One place to back up many games at once, and Checkpoint's own setup with them.
The user asked for: a **Backup** item in the sidebar, above Import; its own page;
pick games one by one, all at once, or by launcher; and a small "Include
settings" section with an on/off toggle.

## What the user sees

```
Backup
Pick the games to back up now.                       

[All games 18] [Steam 9] [Epic 3] [Xbox 2] [Added by you 2] ...   (launcher tags)
[x] Select all 9 shown      Needs a backup only            9 selected

[x] [cover] Elden Ring       Steam · Changed           412 MB
[ ] [cover] Hades            Steam · Backed up          12 MB
...

┌ Include Checkpoint settings                                   [on] ┐
│ Your settings and the games you added by hand, saved in the vault.  │
│ Last saved 2 days ago · Restore…                                    │
└─────────────────────────────────────────────────────────────────────┘

──────── 9 games · 1.2 GB · and settings              [ Back up 9 games ] ─
```

- Launcher tags filter the list. Selection survives filter changes, so a user
  can tick Steam's games, switch to Epic, tick more.
- "Select all shown" ticks or clears every game the current filter shows; with
  a launcher tag active, this is "back up by launcher".
- "Needs a backup only" narrows the list to games whose status is Changed, Never
  backed up or Needs a look.
- Games with no saves found can't be ticked.
- While it runs the bar shows progress ("Backing up 3 of 9 · Elden Ring").
  Then a summary: "8 backed up · 1 couldn't" with each failure in plain words
  (`errorText`) and a link to the game.
- Restore… asks for confirmation, then puts back the settings and hand-added
  games and rescans.

## Rules

- A settings backup holds `Settings` and the hand-added games list. It is
  written to `<vault>/_checkpoint/settings-YYYYMMDD-HHMMSS.json`, so it travels
  with the vault. The last 10 are kept.
- Restoring keeps the current vault folder and the game-list update markers
  (`vault_dir`, `manifest_checked`, `manifest_etag`): those describe this PC,
  not the user's choices. Hand-added games merge by key; the backup wins.
- Each game goes through the existing manual backup path, so slot rules, the
  "needs a look" refusal and retention all apply unchanged. One failure doesn't
  stop the rest.
- Sidebar order: Library, Vault, Backup, Import, Activity; Settings at the foot.
  Ctrl+1..6 follows that order with Settings last.

## Approaches

1. **Page that loops over the existing per-game backup** (chosen): one new
   command takes the chosen keys, calls the same backup each game already uses,
   and collects results. No new archive format; no new failure modes.
2. One combined archive with every game: portable as a single file, but it
   duplicates the vault, breaks per-game versions and slots, and the Import
   wizard would need a new path. Rejected.
3. Settings inside each game archive: no single place to restore from.
   Rejected.

## Left to the builder

Icon choice, exact copy, and how the result summary animates, within DESIGN.md.
