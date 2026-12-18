# Save Slots Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Several named saves per game. One click switches the save folder to a chosen save, and the save being played updates automatically.

**Architecture:** Each vault backup gains a `slot` id. A slot's newest backup is its current state and older ones are its history. `slots.json` in the vault holds names and the active slot; archives also carry slot id and name so the index can be rebuilt. A new `switch` module in `checkpoint-core` does: back up the progress being left, write the chosen save, remove leftover save files, set active, and roll back on failure. The Tauri shell exposes commands. The React detail panel lists the saves.

**Tech Stack:** Rust (checkpoint-core, Tauri 2), `sysinfo` (Windows only) for running-process checks, React 19 + motion.

**Spec:** `docs/superpowers/specs/2026-12-18-save-slots-design.md`

## Global Constraints

- Default slot id `main`, default name `Main save`. Backups with no slot belong to `main`. No data migration.
- Retention: newest `settings.retention` (default 10) unpinned, unprotected backups **per slot**.
- A switch never deletes a file that isn't in the live save set scanned just before the switch.
- Archive format stays `1`. New manifest fields are optional and skipped when `None`.
- UI copy: plain language, "save" for a slot, "Playing now" for the active slot, "history" for older versions.
- Motion 120–220 ms; DESIGN.md palette; Press Start 2P only for small markers.

## Review Focus

1. Switch target has a file the live set lacks, and the live set has a file the target lacks: the folder must equal the target afterwards.
2. Switch fails part-way (unwritable destination): previous state restored, active slot unchanged, error reported.
3. Live saves unchanged since the active slot's newest backup: no duplicate history entry on switch.
4. `index.json` and `slots.json` deleted: slots and names come back from archives; active falls back to the slot of the newest non-safety backup.
5. "Add from files" given a lone `ER0000.sl2` while the live save is `<root>/7656.../ER0000.sl2`: mapped under the same account folder.

---

### Task 1: Vault slots

**Files:** Modify `crates/checkpoint-core/src/{archive.rs,vault.rs,vault_tests.rs}`

**Interfaces — Produces:**
- `ArchiveManifest`/`ArchiveMeta`: `slot: Option<String>`, `slot_name: Option<String>`.
- `BackupEntry.slot: String` (`#[serde(default = "main")]`).
- `BackupRequest.slot: Option<String>` (`None` = the game's active slot).
- `pub const MAIN_SLOT: &str = "main"`.
- `#[serde(rename_all="camelCase")] pub struct Slot { id: String, name: String, created: DateTime<Utc> }`.
- `pub struct SlotState { active: String, slots: Vec<Slot> }`.
- `Vault::{slots(&str) -> Result<SlotState>, create_slot(&str, &str) -> Result<Slot>, rename_slot(&str, &str, &str) -> Result<()>, delete_slot(&str, &str) -> Result<()>, set_active(&str, &str) -> Result<()>, latest_in_slot(&str, &str) -> Result<Option<BackupEntry>>, assign_slot(backup_id, slot) -> Result<BackupEntry>}`.
- `apply_retention(game_key, keep)` keeps `keep` per slot.

- [ ] **Step 1: Write the failing tests** in `vault_tests.rs`:
  - `slots_default_to_main`: `slots("Hollow Knight")` with no backups → `active == "main"`, one slot named `Main save`.
  - `backup_goes_to_active_slot`: create slot `Mid-game`, `set_active`, back up → entry `.slot == mid.id`, `latest_in_slot(mid)` is that entry.
  - `rename_and_delete_slot`: rename to `Endgame` is listed; deleting the active slot errors; deleting another removes its archives.
  - `slots_rebuilt_from_archives`: backups in `main` and `Mid-game`, delete `index.json` and `slots.json` → both slots are back with their names, and the active slot is that of the newest backup.
  - `retention_is_per_slot`: 3 backups in main and 2 in mid, `apply_retention(key, 1)` → 1 left in each.
- [ ] **Step 2:** `cargo test -p checkpoint-core vault` → FAIL (missing items).
- [ ] **Step 3:** Implement. `slots.json` = `{ "games": { key: { "active": id, "slots": [Slot] } } }`. `slots()` merges the file with slot ids seen in entries, naming unknown ids from their newest archive's `slot_name` (else `Save`). Active falls back to the newest non-safety entry's slot, else `main`.
- [ ] **Step 4:** `cargo test -p checkpoint-core` → all pass.
- [ ] **Step 5:** Commit `feat(core): save slots in the vault`.

### Task 2: Switch

**Files:** Create `crates/checkpoint-core/src/{switch.rs,switch_tests.rs}`. Modify `restore.rs` (extract `write_files`), `platform.rs`, `lib.rs`, `Cargo.toml`.

**Interfaces — Produces:**
- `Platform::running_programs(&self) -> Vec<PathBuf>` (default empty). `FakePlatform.running: Vec<PathBuf>`. Windows uses `sysinfo`.
- `pub fn running_program(platform: &dyn Platform, install_dir: &Path) -> Option<String>`: file name of a running program inside `install_dir` (case-insensitive prefix).
- `pub struct SwitchRequest<'a> { game: ArchiveGame, live: &'a SaveSet, ctx: &'a PathContext, store: String, machine: String, registry: Option<Value>, to: String }`.
- `#[serde(rename_all="camelCase")] pub struct SwitchOutcome { from: String, to: String, written: usize, skipped: usize, removed: usize, saved_progress: Option<BackupEntry> }`.
- `pub fn switch(vault, platform, req, progress) -> Result<SwitchOutcome>`.
- `restore::write_files(plan, reader, platform, progress) -> RestoreOutcome` (used by `apply`).

- [ ] **Step 1: Tests** in `switch_tests.rs`:
  - `switch_mirrors_target_and_keeps_progress`: main = {a.sav "end", b.sav}, mid = {a.sav "mid", c.sav}. Live = main plus a later edit to a.sav. Switch to mid → the folder holds exactly a.sav "mid" and c.sav, and b.sav is gone. Active is mid. Main's newest backup has a.sav with the edited content.
  - `switch_skips_duplicate_progress_backup`: live equals main's newest → `saved_progress` is None.
  - `switch_rolls_back_on_failure`: the target file path is blocked by a directory of the same name → Err; the live files are unchanged and active is still main.
  - `switch_to_empty_or_same_slot_errors`.
  - `running_program_matches_install_dir`.
- [ ] **Step 2:** Run → FAIL.
- [ ] **Step 3:** Implement as in the spec. Leftovers = live absolute paths (compared by lowercased `/` path) not in the planned targets. Delete them only after all writes succeed. On a write failure, restore the saved-progress archive (or the from-slot's newest) with `write_files`, remove files the failed attempt created, and return Err `"Couldn't switch: …. Your <from> save was put back."`
- [ ] **Step 4:** `cargo test -p checkpoint-core` → pass.
- [ ] **Step 5:** Commit `feat(core): switch between saves`.

### Task 3: Add a save from files

**Files:** Create `crates/checkpoint-core/src/{import_files.rs,import_files_tests.rs}`.

**Produces:** `pub fn saves_from_files(live: &SaveSet, picked: &[PathBuf]) -> Result<SaveSet>`. Each element is a file or a folder; folders are walked, with paths relative to the folder.

- [ ] **Step 1: Tests:**
  - `lone_file_maps_under_account_folder`: live `<winAppData>/EldenRing` rel `76561198/ER0000.sl2`; picked `/x/ER0000.sl2` → rel `76561198/ER0000.sl2`, root 0.
  - `folder_keeps_layout`: picked folder with `slots/a.sav` and `b.sav` matching live → same rels.
  - `unrelated_files_error`: picked `notes.txt` while live has files → Err naming the game's save file names.
  - `single_root_without_files_falls_back`: one root and no live files → root 0, rel = file name.
- [ ] **Step 2–4:** RED, implement (vote on `(root, prefix)` by live rels ending with the picked rel, case-insensitive), GREEN.
- [ ] **Step 5:** Commit `feat(core): build a save from picked files`.

### Task 4: Library views know the active save

**Files:** Modify `crates/checkpoint-core/src/{library.rs,library_tests.rs}`.

**Produces:** `build_views(scanned, backups, slots: &HashMap<String, SlotState>)`. Status compares against the newest non-safety backup **in the active slot**. `GameView` gains `active_save: String` (name) and `save_count: usize`.

- [ ] **Step 1:** Test `status_uses_active_slot`: main's newest matches live, mid's newest doesn't. Active = main → Protected; active = mid → Changed.
- [ ] **Step 2–4:** RED, implement, GREEN (update existing callers and tests to pass `&HashMap::new()`).
- [ ] **Step 5:** Commit `feat(core): game views follow the save being played`.

### Task 5: Tauri commands and automatic updates

**Files:** Modify `src-tauri/src/{state.rs,commands.rs,lib.rs,scheduler.rs}`, `crates/checkpoint-core/Cargo.toml` (`sysinfo` for Windows only).

**Produces commands:** `list_saves(gameKey) -> SaveView[]` (`{id,name,created,active,updated,size,versions,latestId}`), `create_save(gameKey, name, source)` where source is `{kind:"current"}|{kind:"files",paths}|{kind:"archive",path}`, `rename_save`, `delete_save`, `switch_save(gameKey, saveId) -> SwitchOutcome`. `backup_changed` skips running games. The window regaining focus runs scan plus `backup_changed` (at most once a minute). The first scheduled run happens right after the startup scan.

- [ ] **Step 1:** `cargo build -p checkpoint` and `cargo check --target x86_64-pc-windows-msvc -p checkpoint` → OK. `cargo test --workspace` → pass.
- [ ] **Step 2:** Commit `feat(app): save commands, focus check, skip running games`.

### Task 6: Saves panel UI

**Files:** Modify `src/api/{types.ts,index.ts,mock.ts}`, `src/screens/Library/GameDetail.tsx`, `src/styles/screens.css`. Create `src/features/saves/{SavesPanel.tsx,SaveCard.tsx,AddSaveDialog.tsx,useSaves.ts}`, `src/lib/saves.test.ts` (helpers `switchMessage`, `saveMeta`).

- [ ] **Step 1:** Vitest for `saveMeta` ("Updated 2 h ago · 3 versions · 1.2 MB") and `switchMessage` (Steam games mention Steam Cloud) → RED, then GREEN.
- [ ] **Step 2:** The panel lists saves, with the active one first and marked Playing now. Click a name to rename it. Switch confirms, then shows a toast with **Undo**. History expands to the existing `BackupRow`s for that slot. Add save opens a dialog with three sources.
- [ ] **Step 3:** `npx tsc -b`, `npm test`, `npm run build`. Playwright screenshots: panel, add dialog, switch confirm, after-switch toast.
- [ ] **Step 4:** Commit `feat(ui): saves panel with switch, rename and add`.

### Task 7: Docs

- [ ] README "Saves" section; push the branch.

---

## Addendum tasks (cloud safeguards, plain errors)

### Task 8: Recognise the save in the folder; switch marks
**Files:** create `crates/checkpoint-core/src/{autosave.rs,autosave_tests.rs}`; modify `vault.rs`, `switch.rs`.
**Produces:**
- `SwitchMark { at, to, played }`.
- `SlotState.{switched: Option<SwitchMark>, review: bool}`.
- `Vault::{mark_switched, mark_played, clear_switch, set_review}`.
- `matching_slot(vault, key, live) -> Result<Option<String>>`.
- `enum AutoAction { Nothing, Backup, Recognised(String), Review }`.
- `decide(vault, key, live, played) -> Result<AutoAction>`.
- `switch()` calls `mark_switched`.

Tests:
- `recognises_other_save`;
- `same_content_as_active_is_nothing`;
- `new_progress_backs_up`;
- `unplayed_change_after_switch_needs_review` (played = true gives Backup; `mark_played` gives Backup);
- `pending_review_does_nothing`;
- `switch_sets_mark`.

### Task 9: Steam LastPlayed
`detect::steam::last_played(steam_root, appid) -> Option<DateTime<Utc>>`. It takes the maximum over
`userdata/*/config/localconfig.vdf`. Test with a fixture.

### Task 10: Plain-language I/O errors (core)
`crate::explain::io(e: &io::Error) -> String` gives "<what happened>. <what to do>." followed by
" Details: <raw>". `Error::Io` displays it, and so do `restore` write failures. Tests cover access
denied, file in use (Windows 32/33), disk full (`StorageFull` or Windows 112), not found, and
other errors.

### Task 11: Shell
- `check_now` follows `decide`.
- The minute tick marks games running since a switch as played.
- `resolve_review(gameKey, target)`, where target is a save id or `{ new: name }`.
- `switch_save` refuses Xbox games.
- `GameView.needs_review` and `GameView.can_switch`.

Must build on Linux and pass `cargo check` for windows-msvc.

### Task 12: UI
- `explainError(e) -> { message, details }`, with vitest RED→GREEN; used by every error toast,
  dialog and the Activity list.
- "Needs a look" banner with choices.
- Xbox note.
- Steam tip.
- Screenshots.
