# Play Button, Play Sessions and Save-Safety Fixes Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A Play button that starts a game with the save marked "Playing now" and stores progress when it closes, plus the safety fixes: restored files get today's date, thinning never removes backups made by hand, and new backups are checked before thinning.

**Architecture:** The pure logic goes in `checkpoint-core`, where it can be tested: the session tracker, launch targets and program candidates, thinning rules, the "settled" folder state and the Steam Cloud check. The Tauri shell (`src-tauri`) adds a sessions loop that replaces `watch_played`, a `play_game` command and the backup-now result. The React game page gets the Play button, the disabled states and the program picker, using the existing dialog style.

**Tech Stack:** Rust (Tauri 2, chrono, sysinfo through `Platform`), React 19 + TypeScript, Vitest.

**Spec:** `docs/superpowers/specs/2026-12-19-play-and-safety-design.md`

## Global Constraints

- No new screens or layout. Play goes in the existing game page header (`.detail-actions`).
- Do not run `cargo fmt`. Hand-format Rust to the repo style (lines up to ~160).
- Front end: `npx prettier --single-quote --print-width 160 --write <files>`.
- Motion 120–220 ms. Respect reduced motion (DESIGN.md).
- Session end: 10 s with no program from the install folder running. Play waits 3 min for the game to appear.
- Polling: 5 s while a session is open or Play is pending; otherwise 60 s.
- Default "Automatic backups kept per save": 5. Existing settings keep their number. Daily tier: 7 days. No weekly tier.
- Copy, exact:
  - "Close the game first"
  - "Progress saved to <save>"
  - "Nothing changed since the last backup"
  - "If Steam asks which files to keep, choose the ones on this PC."
  - "Automatic backups kept per save"
- Launch URLs, exact:
  - Steam: `steam://rungameid/<appid>`
  - Epic: `com.epicgames.launcher://apps/<AppName>?action=launch&silent=true`
  - Ubisoft: `uplay://launch/<id>/0`
- No Play button for Xbox, SavesOnly, or games with no install folder.

## Review Focus

- A game started outside Checkpoint (from Steam) and closed: progress lands in "Playing now", with no "Needs a look". Covered by the tracker test plus the session-end handler using `backup_into`, which reconciles first.
- A launcher stub that exits while the real game starts from the same folder: the session must not end and restart. The 10 s grace handles it (`tracker_keeps_session_through_short_gap`).
- Restore of an *older* version must not be marked settled, or the restored state would read as "backed up" while the newest backup differs (`settle_only_when_content_matches_newest`).
- Thinning when the newest backup of a save fails its check: nothing is removed and the error is reported (`retention_skips_when_newest_is_damaged`).
- A save holding only manual backups, with keep = 1: none removed (`thinning_never_drops_manual_or_imported`).

---

### Task 1: Restored files get the current time; settled folder state

**Files:**
- Modify: `crates/checkpoint-core/src/archive.rs` (`extract_to`)
- Modify: `crates/checkpoint-core/src/vault.rs`: `Settled`, `SlotState.settled`, `GameSlots.settled`, `Vault::mark_settled`, `pub fn in_step`
- Modify: `crates/checkpoint-core/src/autosave.rs`: `pub fn settle`
- Modify: `crates/checkpoint-core/src/switch.rs`: the `changed` check uses `in_step`
- Modify: `crates/checkpoint-core/src/library.rs`: `build_views` uses `in_step`
- Modify: `src-tauri/src/saves.rs` (after switch) and `src-tauri/src/commands.rs` (`apply_restore`, `undo_restore`): call `autosave::settle` with fresh saves
- Tests: `archive_tests.rs`, `autosave_tests.rs`, `library_tests.rs`

**Interfaces:**
- Produces:
  - `pub struct Settled { pub backup: String, pub fingerprint: String }`
  - `SlotState.settled: Option<Settled>`
  - `Vault::mark_settled(&self, game_key: &str, s: Option<Settled>) -> Result<()>`
  - `pub fn in_step(latest: &BackupEntry, settled: Option<&Settled>, fp: &str) -> bool`: true when `latest.fingerprint == fp`, or when settled names `latest.id` with `fp`
  - `autosave::settle(vault: &Vault, game_key: &str, live: &SaveSet) -> Result<bool>`: when `matching_slot` equals the active save, records `Settled { backup: latest_in_slot(active).id, fingerprint: fingerprint(live) }` and returns true; otherwise clears it and returns false

- [ ] Test `extract_writes_current_time`: extract a file whose manifest `modified` is 2020. The resulting mtime is ≥ test start minus 2 s.
- [ ] Test `settle_marks_same_content_with_new_dates_as_backed_up`:
  - back up;
  - rewrite the same bytes with a new mtime;
  - `settle` returns true;
  - `build_views` status is `Protected`.
- [ ] Test `settle_only_when_content_matches_newest`: folder content equals an older backup. `settle` returns false and the status stays `Changed`.
- [ ] Test `settled_state_ends_with_next_backup`: after a new backup with different content, an old `Settled` no longer applies (its id doesn't match).
- [ ] Run them and confirm they FAIL: `cargo test -p checkpoint-core settle extract_writes`.
- [ ] Implement:
  - remove the `set_modified` lines in `extract_to`, plus `filetime_from` if it is unused;
  - add the vault fields, keeping `serde(default, skip_serializing_if)` as for `review`;
  - add `in_step` and `settle`;
  - use `in_step` in `build_views` and in `switch.rs` step 1, where `slots(&key)?.settled` is available.
- [ ] Shell:
  - after a successful switch, call `settle(&vault, key, &fresh)` (fresh saves are already computed there);
  - in `apply_restore` with no failure, and in `undo_restore`, call `settle` with `st.fresh_saves(&game)` when the game is scanned.
- [ ] Run `cargo test --workspace`. Expected: all pass.
- [ ] Commit: "Restored files get today's date; don't count new dates as progress".

### Task 2: Thinning keeps hand-made backups; check before thinning; default 5

**Files:**
- Modify: `crates/checkpoint-core/src/vault.rs`: `thin` rewrite, `apply_retention` verify
- Modify: `crates/checkpoint-core/src/library.rs`: `Settings::default().retention = 5`
- Modify: `src-tauri/src/state.rs`, `src-tauri/src/saves.rs`: report an `apply_retention` error to Activity
- Modify: `src/screens/Settings/Settings.tsx`: label and note
- Modify: `src/api/mock.ts`: retention 5
- Tests: `vault_tests.rs`

**Interfaces:**
- Produces: `thin(entries, keep, now)` keeps its signature. New rule per save:
  - never drop `Manual` or `Imported`;
  - never drop protected entries;
  - never drop the save's newest entry;
  - automatic entries (`Scheduled`, plus `Safety` past its pin): the newest `keep` stay, plus the newest of each day for days 1–6; the rest go.
- `apply_retention` reads back and verifies (`ArchiveReader::open(path)?.verify()`) the newest entry of every save that loses an entry, before removing anything. On a failed check it returns `Err` and removes nothing.

- [ ] Tests:
  - replace `thinning_keeps_recent_then_one_a_day_then_one_a_week` with `thinning_keeps_recent_then_one_a_day`, using the same hours and keep 2. Expected kept: `main-1, main-2, main-30, main-50`;
  - add `thinning_never_drops_manual_or_imported` (keep 1, all Manual/Imported: none dropped);
  - add `thinning_keeps_newest_of_each_save` (keep 0: the newest stays);
  - add `retention_skips_when_newest_is_damaged`: real vault, 3 backups; overwrite every object file of the newest with garbage; `apply_retention(KEY, 1)` returns Err and `list()` still has 3.
- [ ] Run `cargo test -p checkpoint-core thinning retention`. Expected: FAIL.
- [ ] Implement. Update the doc comment of `thin` and the README thinning paragraph.
- [ ] Shell: `backup_into` and switch log `ActivityKind::Error` "Old backups of <title> were kept" with the error text when `apply_retention` fails.
- [ ] Settings.tsx: label "Automatic backups kept per save". Note: "Backups you make yourself, pinned ones and the newest of each save are never removed. Checkpoint also keeps one a day for the last week."
- [ ] Run `cargo test --workspace` and `npx tsc -b`. Expected: pass.
- [ ] Commit: "Never thin hand-made backups; check the newest backup before thinning".

### Task 3: "Back up now" with nothing changed

**Files:**
- Modify: `src-tauri/src/state.rs`: `pub fn backup_now(&self, app, key, label) -> Result<Option<BackupEntry>, String>`
- Modify: `src-tauri/src/commands.rs`: `backup_game` returns `Option<BackupEntry>`
- Modify: `src/api/types.ts`, `src/api/mock.ts`: `backupGame(...) : Promise<BackupEntry | null>`; mock returns null when the status is `protected`
- Modify: `src/app/store.tsx` `backup()`: null shows toast `{ tone: 'neutral', title: 'Nothing changed since the last backup' }` and still returns true
- Modify: other callers of `api.backupGame` (mock `backupChanged` / `backupGames`): skip nulls

- `backup_now`: take the work lock, then `fresh_saves` and `reconcile`. Results:
  - `UpToDate` returns `Ok(None)`;
  - `Review` returns `Err(review_message)`;
  - `Ready`: drop the lock, then `backup_into(app, key, label, Manual, None).map(Some)`.
- [ ] Test in Vitest (`src/app/store` has no tests, so use the mock): `mock backupGame returns null for an unchanged game`.
- [ ] Implement, then run `npx tsc -b`, `npx vitest run` and `cargo check -p checkpoint`.
- [ ] Commit: "Back up now says when nothing changed".

### Task 4: Play sessions

**Files:**
- Create: `crates/checkpoint-core/src/sessions.rs` and `sessions_tests.rs`
- Modify: `crates/checkpoint-core/src/switch.rs`: extract `pub fn is_inside(exe: &Path, dir: &Path) -> bool`
- Modify: `crates/checkpoint-core/src/vault.rs`: `PlaySession { start, end }`, `SlotState.last_session`, `Vault::record_session`
- Modify: `crates/checkpoint-core/src/library.rs`: `GameView.running: bool` (`serde(default)`), filled by the app
- Create: `src-tauri/src/sessions.rs` (loop and end handling)
- Modify: `src-tauri/src/scheduler.rs` (drop the `watch_played` call), `src-tauri/src/autocheck.rs` (remove `watch_played`), `src-tauri/src/state.rs` (`sessions: Mutex<Tracker>`, `play_pending: Mutex<Option<(String, Instant)>>`, `library()` sets `running`), `src-tauri/src/lib.rs` (start the loop)

**Interfaces:**
- Produces (core):
  - `pub const SESSION_GRACE: Duration = 10 s`
  - `pub struct Tracker`
  - `Tracker::update(&mut self, now: DateTime<Utc>, running: &HashSet<String>) -> Vec<SessionEvent>`
  - `Tracker::is_open(&self, key) -> bool`
  - `Tracker::any_open(&self) -> bool`
  - `pub enum SessionEvent { Started(String), Ended { key: String, start: DateTime<Utc>, end: DateTime<Utc> } }`, where `end` = the last time it was seen running
  - `pub fn running_games(programs: &[PathBuf], games: &[(String, PathBuf)]) -> HashSet<String>`
- Shell: event `session-saved` `{ title, save }`; event `session-failed` `{ title, error }`.

- [ ] Tests:
  - `tracker_starts_and_ends_after_grace`: running at t0 gives Started; running at t5; absent at t10 gives none; absent at t16 gives Ended{start t0, end t5};
  - `tracker_keeps_session_through_short_gap`: absent for 6 s, then running again gives no events;
  - `running_games_matches_install_folder` (prefix `Game` must not match `Game2`);
  - `record_session_is_kept_with_saves`.
- [ ] Run `cargo test -p checkpoint-core sessions`. Expected: FAIL.
- [ ] Implement core. In `switch::running_program`, use `is_inside`.
- [ ] Shell loop:
  - every 5 s, poll if `any_open() || pending within 3 min || 60 s since the last poll`;
  - on `Started`, call `vault.mark_played`, then emit `library-updated`;
  - on `Ended`:
    - call `record_session`;
    - if the game's view status is Changed, call `backup_into(app, key, None, Scheduled, None)`;
    - Ok emits `session-saved` with the active save name; Err emits `session-failed`;
    - always emit `library-updated` and clear a matching pending play;
  - running games come from `platform.running_programs()` against scanned games with an install dir.
- [ ] Run `cargo test --workspace` and `cargo check --target x86_64-pc-windows-msvc -p checkpoint`.
- [ ] Commit: "Watch play sessions and store progress when a game closes".

### Task 5: Launching (core + `play_game` command)

**Files:**
- Create: `crates/checkpoint-core/src/launch.rs` and `launch_tests.rs`
- Modify: `crates/checkpoint-core/src/detect/steam.rs`: `pub fn has_cloud(steam: &Path, appid: &str) -> bool` (any `userdata/*/<appid>/remotecache.vdf`)
- Modify: `crates/checkpoint-core/src/library.rs`:
  - `GameView.steam_cloud: bool` and `GameView.launch: Option<String>`, where `launch` is `"url" | "program"` and `None` means no Play, all `serde(default)`;
  - `Settings.programs: BTreeMap<String, PathBuf>`
- Create: `src-tauri/src/play.rs`: commands `play_game(key, program: Option<PathBuf>) -> PlayResult`, `program_candidates(key) -> Vec<PathBuf>`, `set_program(key, program)`
- Modify: `src-tauri/src/lib.rs` (register), `src-tauri/src/state.rs` `library()` (fill `steam_cloud`, `launch`)

**Interfaces:**
- Produces:
  - `pub enum Launch { Url(String), Program(PathBuf), Pick(Vec<PathBuf>), None }`
  - `pub fn launch_target(store: Store, store_id: Option<&str>, install_dir: &Path, chosen: Option<&Path>) -> Launch`
  - `pub fn program_candidates(install_dir: &Path) -> Vec<PathBuf>`
  - `PlayResult` (serde tag `kind`, camelCase): `Launched`, `Pick { candidates: Vec<PathBuf> }`, `Review { message: String }`
- Candidates:
  - `.exe` files at depth ≤ 2, sorted;
  - names starting with `unins`, or containing `setup`, `crash`, `redist`, `vc_redist`, `dxsetup`, `ue4prereq`, `launcherhelper` or `easyanticheat` (case-insensitive), are excluded;
  - if exactly one candidate is at depth 0, it is the only result.
- `launch_target`:
  - Steam/Epic/Ubisoft with an id give `Url` (exact URLs from Global Constraints);
  - Xbox, SavesOnly, or an empty install dir give `None`;
  - otherwise `chosen`, if it is a file inside `install_dir`, gives `Program`; then 1 candidate gives `Program`, more than one gives `Pick`, 0 gives `None`.

- [ ] Tests:
  - `steam_epic_ubisoft_urls`;
  - `xbox_and_saves_only_have_no_launch`;
  - `program_candidates_skip_helpers`;
  - `single_top_level_program_wins`;
  - `chosen_program_outside_folder_is_ignored`;
  - `has_cloud_finds_remotecache`.
- [ ] Run `cargo test -p checkpoint-core launch has_cloud`. Expected: FAIL.
- [ ] Implement core.
- [ ] `play_game`:
  - Err "<title> is already running." if the tracker has it open;
  - `program`, if given, is saved to `settings.programs`;
  - reconcile under the work lock: Review returns `PlayResult::Review`; Ready drops the lock, then `backup_into(.., Scheduled, None)`, with errors returned;
  - then `launch_target`: `Pick` returns candidates; `Url` uses `tauri_plugin_opener::OpenerExt::opener().open_url`; `Program` uses `std::process::Command::new(p).current_dir(parent).spawn()`;
  - set `play_pending`, log Activity "<title> started", return `Launched`.
- [ ] Run `cargo test --workspace` and the Windows `cargo check`.
- [ ] Commit: "Play: launch games with the save being played".

### Task 6: Game page UI

**Files:**
- Modify: `src/api/types.ts`, `src/api/index.ts`, `src/api/mock.ts`:
  - `GameView.running`, `steamCloud`, `launch`;
  - `playGame`, `programCandidates`, `setProgram`;
  - `PlayResult`
- Create: `src/features/play/PlayButton.tsx`, `src/features/play/ProgramPicker.tsx`
- Modify: `src/screens/Game/GamePage.tsx`:
  - Play first in `.detail-actions`, primary;
  - Back up now becomes default when Play is shown;
  - Restore… and Remove are disabled with the title "Close the game first" while `game.running`
- Modify: `src/screens/Game/RemoveGame.tsx`, `src/features/saves/SavesPanel.tsx` / `SaveCard.tsx`: disabled with "Close the game first" while running; the switch confirm adds the Steam Cloud line when `game.steamCloud`
- Modify: `src/app/store.tsx`: listen to `session-saved` (success toast "Progress saved to <save>", detail = title) and `session-failed` (danger toast)
- Tests: `src/features/play/play.test.ts` (pure helper `playLabel(game, starting)`, which returns "Play" / "Starting…" / "Playing")

- PlayButton behaviour:
  - click calls `playGame`;
  - `launched` shows "Starting…" until `game.running`, or 3 min;
  - `pick` opens ProgramPicker; choosing calls `playGame(key, path)`;
  - `review` shows a toast with the message;
  - a "Change program" text link under the actions when `launch === 'program'` opens the picker in set-only mode (`setProgram`).
- [ ] Write `play.test.ts`. Run `npx vitest run src/features/play`. Expected: FAIL.
- [ ] Implement, then run prettier, `npx tsc -b`, `npx vitest run` and `npm run build`.
- [ ] Browser check with the mock (Playwright, `npm run dev`):
  - Play shows;
  - mock running state shows "Playing" and disabled buttons;
  - the picker opens.
- [ ] Commit: "Game page: Play button, program picker, close-the-game-first states".

### Task 7: Docs

- [ ] README:
  - a Play section;
  - an updated thinning paragraph;
  - a note on restored-file dates.
- [ ] DESIGN.md: a Play button note if any new motion.
- [ ] Commit and push to `claude/dazzling-knuth-7f6u6n`.

## Final checks

- `cargo test --workspace`: all pass.
- `cargo check --target x86_64-pc-windows-msvc -p checkpoint`: OK.
- `npx tsc -b`, `npx vitest run`, `npm run build`: clean.
