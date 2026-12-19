# Finding Saves Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Find save folders beyond the Ludusavi database (real Windows folders, Steam Cloud's file list) and suggest folders for games with no saves found (by name, and by what changed while the game ran), confirmed by the user.

**Architecture:** A new core module `find` holds pure, testable layers: Steam Cloud location, name matching, changed-file grouping, folder summaries and the suggestions store. Exact layers (Windows folders, unambiguous Steam Cloud folders) feed the save set wherever it is built (`library::scan` and the shell's `fresh_saves`). Guesses go to `suggestions.json`, are shown on `GameView.suggestions`, and become save folders only through the user's **Use this folder** (stored as the game's added folders, `CustomGame.save_dirs`).

**Tech Stack:** Rust (checkpoint-core, Tauri 2 shell), `windows-sys` 0.61 on Windows, React 19 + TypeScript + motion.

**Spec:** `docs/superpowers/specs/2026-12-19-save-finding-design.md`

## Global Constraints

- Push only to `claude/dazzling-knuth-7f6u6n`; never force-push. Commit messages end with the two attribution lines used on this branch.
- Rust: don't run `cargo fmt`; hand-format to the repo style (lines up to ~160).
- TS/CSS: `npx prettier --single-quote --print-width 160`.
- Words: save, backup, backups folder, "Where are the saves?". No "version", "history", "vault", "root" in UI text.
- DESIGN.md: black + orange, Inter, motion 120–220 ms, reduced motion respected.
- Known-folders call is Windows-only; Linux keeps today's context (tests run on Linux).
- Name match and "changed while you played" never add a folder without the user.
- A whole base or search folder (Documents, Saved Games, AppData Roaming/Local/LocalLow, My Games) is never added or suggested.
- Find-my-saves walk: depth ≤ 6, ≤ 100,000 entries total, window start − 5 s to end + 30 s, top 3 groups.

## Review Focus

1. Steam Cloud file found both under Documents and the install folder → ambiguous, must become a suggestion, not a save folder (test in Task 2).
2. A file lying directly in Documents (no subfolder) → never suggests Documents itself (tests in Task 2 and Task 3).
3. A rejected folder that is found again on the next scan or session → stays hidden (test in Task 4).
4. A game the user already has save folders for → no name scan, no find-my-saves (test in Task 4: `wanted_for` false when roots exist).
5. Noise only (logs, shader cache, crash dumps changed during play) → no suggestion (test in Task 3).

---

### Task 1: Real Windows folders

**Files:**
- Modify: `crates/checkpoint-core/src/paths.rs` (PathContext, `expand`, `templatize`, tests module)
- Modify: `crates/checkpoint-core/src/platform.rs` (Windows `base_context`)
- Modify: `crates/checkpoint-core/Cargo.toml` (windows-sys, Windows only)

**Interfaces:**
- Produces: `PathContext.saved_games: Option<PathBuf>`; `expand` maps a template starting with `<home>/Saved Games` to `saved_games` and `<home>/Documents` to `documents` when set; `templatize` maps paths under `saved_games` to `<home>/Saved Games…`.

- [ ] **Step 1: Write failing tests** in `paths.rs` tests:
  - `saved_games_follows_the_real_folder`: ctx with `saved_games = D:/Games/Saved Games` → `expand("<home>/Saved Games/Studio/X", &c) == "D:/Games/Saved Games/Studio/X"`; with `saved_games = None` → `"C:/Users/Ana/Saved Games/Studio/X"`.
  - `documents_under_home_follows_the_real_folder`: ctx `documents = C:/Users/Ana/OneDrive/Documents` → `expand("<home>/Documents/My Games/X", &c) == "C:/Users/Ana/OneDrive/Documents/My Games/X"`.
  - `moved_saved_games_templatizes_back`: `templatize("D:/Games/Saved Games/Studio/X") == "<home>/Saved Games/Studio/X"`.
  - `<home>/Saved GamesX/...` (no boundary) is not remapped.
- [ ] **Step 2:** `cargo test -p checkpoint-core paths` → FAIL (no field `saved_games`).
- [ ] **Step 3:** Add the field; in `expand`, before the placeholder loop, rewrite the prefix (case-sensitive, followed by `/` or end). In `templatize`, add `("<home>/Saved Games", ctx.saved_games)` to the candidates; it wins as the longest prefix. On Windows, `base_context` calls `SHGetKnownFolderPath` (`FOLDERID_Documents`, `FOLDERID_SavedGames`, `FOLDERID_RoamingAppData`, `FOLDERID_LocalAppData`, `FOLDERID_LocalAppDataLow`, `FOLDERID_Profile`, `FOLDERID_Public`, `FOLDERID_ProgramData`; `CoTaskMemFree` the result), each falling back to today's value. Dependency: `windows-sys = { version = "0.61", features = ["Win32_Foundation", "Win32_UI_Shell", "Win32_System_Com"] }` under `[target.'cfg(windows)'.dependencies]`.
- [ ] **Step 4:** `cargo test -p checkpoint-core` → PASS; `cargo check --target x86_64-pc-windows-msvc -p checkpoint-core` → OK.
- [ ] **Step 5:** Commit "Use the real Windows folders for Documents and Saved Games".

### Task 2: Steam Cloud's file list

**Files:**
- Create: `crates/checkpoint-core/src/find/mod.rs`, `crates/checkpoint-core/src/find/steam_cloud.rs`, `crates/checkpoint-core/src/find/steam_cloud_tests.rs`
- Modify: `crates/checkpoint-core/src/lib.rs` (`pub mod find;`), `crates/checkpoint-core/src/library.rs` (`scan`), `src-tauri/src/state.rs` (`fresh_saves`)

**Interfaces:**
- Produces:
  - `pub struct CloudFile { pub name: String, pub root: u32 }`
  - `pub fn parse_remotecache(text: &str) -> Vec<CloudFile>` (skips `ChangeNumber`, `ostype` and any non-block child)
  - `pub struct Bases { pub remote: Option<PathBuf>, pub install: Option<PathBuf>, pub documents, saved_games, roaming, local, local_low: Option<PathBuf> }` and `pub fn Bases::new(ctx: &PathContext, remote: Option<PathBuf>, install: Option<PathBuf>) -> Bases`
  - `pub struct Located { pub folders: Vec<PathBuf>, pub ambiguous: Vec<PathBuf> }`
  - `pub fn locate(files: &[CloudFile], bases: &Bases) -> Located`
  - `pub fn cloud_folders(steam: &Path, appid: u32, install: Option<&Path>, ctx: &PathContext) -> Located` (every `userdata/<user>/<appid>/remotecache.vdf`, merged)
  - `pub fn add_cloud_folders(set: &mut SaveSet, located: &Located, ctx: &PathContext)` (adds each folder not inside an existing root via `SaveSet::add_dir(&templatize(..), ..)`)

- [ ] **Step 1: Write failing tests** (tempdir trees):
  - `parses_file_entries`: a sample vdf with `ChangeNumber`, `ostype`, `"Save/slot0.sav" { "root" "0" ... }`, `"%WinAppDataLocal%Studio/Game/s.sav" { "root" "3" }` → two entries with names and roots.
  - `root_zero_is_the_remote_folder`: `Save/slot0.sav` existing under `remote` → `folders == [remote/Save]`.
  - `token_names_use_their_folder`: `%WinMyDocuments%My Games/G/a.sav` → `[documents/My Games/G]`.
  - `untokened_names_try_each_base`: `Studio/G/a.sav` existing only under `local` → `[local/Studio/G]`.
  - `found_in_two_places_is_ambiguous`: same rel under documents and install → `folders` empty, `ambiguous` both parents.
  - `missing_files_are_ignored`; `files_directly_in_a_base_are_skipped`: `a.sav` directly in documents → nothing.
  - `nested_folders_collapse`: files in `G` and `G/sub` → `[G]`.
  - `adds_only_uncovered_folders`: a set with root `local/Studio` and a located `local/Studio/G` → no new root.
- [ ] **Step 2:** `cargo test -p checkpoint-core steam_cloud` → FAIL (module missing).
- [ ] **Step 3:** Implement with `detect::vdf::parse`. Token map: `WinMyDocuments`→documents, `WinAppDataLocal`→local, `WinAppDataLocalLow`→local_low, `WinAppDataRoaming`→roaming, `WinSavedGames`→saved_games, `GameInstall`→install, `SteamCloudDocuments`→remote. Try order without token: remote (only when root is 0), documents, saved_games, roaming, local, local_low, install. Call sites: in `library::scan` for each installed game with a `steam_id` and a Steam root (`detect::steam::steam_root(platform)`), after `find_saves`; same in `state::fresh_saves`. Ambiguous folders are returned for Task 4 (`ScannedGame` gains `#[serde(default)] pub cloud_guesses: Vec<PathBuf>`).
- [ ] **Step 4:** `cargo test --workspace` → PASS.
- [ ] **Step 5:** Commit "Find save folders from Steam Cloud's file list".

### Task 3: Guesses by name and by what changed during play

**Files:**
- Create: `crates/checkpoint-core/src/find/guess.rs`, `crates/checkpoint-core/src/find/guess_tests.rs`

**Interfaces:**
- Produces:
  - `pub fn search_folders(ctx: &PathContext) -> Vec<PathBuf>` (Documents, Documents/My Games, Saved Games, Roaming, Local, LocalLow; existing only)
  - `pub fn by_name(search: &[PathBuf], names: &[String]) -> Vec<PathBuf>` (folders 1–2 levels under each search folder whose `normalize_name` equals a normalized name; skip empty or noise-only folders; never a search folder itself)
  - `pub fn program_names(install: &Path) -> Vec<String>` (exe file stems in the install folder, depth ≤ 2, helpers excluded like `detect::is_helper_exe`)
  - `pub fn changed_during(search: &[PathBuf], install: Option<&Path>, start: DateTime<Utc>, end: DateTime<Utc>) -> Vec<PathBuf>` (top 3 folders, ranked by changed-file count)
  - `pub fn is_noise(path: &Path) -> bool` (extensions and folder names from the spec, case-insensitive; plus the AppData noise folders)
- [ ] **Step 1: Write failing tests:**
  - `matches_folders_named_like_the_game`: `Roaming/Hollow Knight/user1.dat` and `LocalLow/Team Cherry/Hollow Knight/x.dat` with names `["Hollow Knight"]` → both folders.
  - `matches_program_names`: `Documents/MyGame/s.sav`, names from `program_names` of an install dir holding `MyGame.exe`, `UnityCrashHandler64.exe` → `[Documents/MyGame]`.
  - `ignores_noise_only_folders`: `Local/Hollow Knight/logs/a.log` only → nothing.
  - `finds_what_changed_during_play`: files with mtimes inside and outside the window (set with `filetime`) → only the folder of the inside files.
  - `groups_by_first_folder`: `LocalLow/Studio/Game/saves/a.sav` and `.../saves/b.sav` → `[LocalLow/Studio/Game/saves]`.
  - `never_suggests_a_search_folder`: a changed `Documents/a.sav` → nothing.
  - `noise_changes_are_ignored`: `Local/Game/ShaderCache/x.bin`, `Local/CrashDumps/g.dmp`, `Local/Game/game.log` → nothing.
  - `keeps_the_three_busiest`: 4 groups with 1,2,3,4 files → the 3 with most, busiest first.
- [ ] **Step 2:** `cargo test -p checkpoint-core guess` → FAIL.
- [ ] **Step 3:** Implement with `walkdir` (`max_depth(6)`, `filter_entry` dropping noise folders, an entry counter stopping at 100,000). Group key: first path component under the search folder (the install folder is one group); the suggestion is the deepest common parent folder of the group's files, never equal to the search folder.
- [ ] **Step 4:** `cargo test --workspace` → PASS.
- [ ] **Step 5:** Commit "Guess save folders by name and by what changed during play".

### Task 4: Suggestions store, scan and session wiring

**Files:**
- Create: `crates/checkpoint-core/src/find/suggestions.rs`, `crates/checkpoint-core/src/find/suggestions_tests.rs`
- Modify: `crates/checkpoint-core/src/library.rs` (`AppStore` load/save, `GameView.suggestions`), `src-tauri/src/state.rs` (`scan`, `library`), `src-tauri/src/sessions.rs` (session end)

**Interfaces:**
- Produces:
  - `pub enum Reason { Steam, Played, Name }` (serde camelCase, ordered best first)
  - `pub struct SaveSuggestion { pub path: PathBuf, pub reason: Reason, pub file_count: usize, pub size: u64, pub last_modified: Option<DateTime<Utc>> }` (serde camelCase)
  - `#[derive(Default)] pub struct Suggestions { pub games: BTreeMap<String, GameSuggestions> }`, `pub struct Found { pub path: PathBuf, pub reason: Reason }`, `pub struct GameSuggestions { pub found: Vec<Found>, pub rejected: Vec<PathBuf> }`
  - `impl Suggestions { pub fn offer(&mut self, key: &str, paths: &[PathBuf], reason: Reason) -> bool /* true if anything new */; pub fn reject(&mut self, key: &str, path: &Path); pub fn accept(&mut self, key: &str, path: &Path); pub fn for_game(&self, key: &str) -> Vec<(PathBuf, Reason)> /* rejected removed, missing folders removed, best reason per path, at most 3 */ }`
  - `pub fn summarize(path: &Path, reason: Reason) -> SaveSuggestion`
  - `pub fn wanted_for(game: &ScannedGame) -> bool` (installed, not SavesOnly, `saves.roots` empty)
  - `AppStore::load_suggestions() -> Suggestions`, `AppStore::save_suggestions(&Suggestions) -> Result<()>` (`suggestions.json`)
  - `GameView.suggestions: Vec<SaveSuggestion>` (`#[serde(default)]`, filled by the app)
- [ ] **Step 1: Write failing tests:**
  - `rejected_paths_never_come_back`: offer A, reject A, offer A again → `for_game` empty and `offer` returns false.
  - `same_folder_keeps_the_best_reason`: offer A as Name, then as Steam → one entry, Steam.
  - `accept_removes_it`; `at_most_three`; `missing_folders_are_dropped`.
  - `summarize_counts_files_and_size`.
  - `wanted_only_when_nothing_found`: game with a root → false; installed game with no roots → true; SavesOnly → false.
- [ ] **Step 2:** `cargo test -p checkpoint-core suggestions` → FAIL.
- [ ] **Step 3:** Implement. Wiring:
  - `state::scan`: after the scan, for each game with `wanted_for`: offer `cloud_guesses` as Steam and `by_name(search_folders(ctx), [title, install folder name] + program_names(install))` as Name; save.
  - `state::library`: `g.suggestions = sugg.for_game(&g.key).map(summarize)` only when `g.roots.is_empty()`.
  - `sessions.rs` `Ended`: if the scanned game is `wanted_for`, run `changed_during(search_folders(ctx), Some(install), start, end)`, `offer(.., Played)`; when it returns true emit `saves-suggested { title }`.
- [ ] **Step 4:** `cargo test --workspace` → PASS; `cargo check --target x86_64-pc-windows-msvc -p checkpoint` → OK.
- [ ] **Step 5:** Commit "Keep save folder suggestions and offer them after scans and play".

### Task 5: Commands and the confirm list

**Files:**
- Modify: `src-tauri/src/commands.rs`, `src-tauri/src/lib.rs` (register), `src/api/types.ts`, `src/api/index.ts`, `src/api/mock.ts`, `src/app/store.tsx` (toast), `src/screens/Game/SaveLocations.tsx`, `src/screens/Game/SaveLocations.test.ts`, `src/styles/screens.css`, `README.md`

**Interfaces:**
- Consumes: `Suggestions::accept/reject`, `GameView.suggestions`.
- Produces:
  - Commands `use_save_folder(key: String, path: PathBuf) -> LibraryPayload` (append `path` to the `CustomGame` with that key, creating `{ key, title, save_dirs: [path], install_dir: None }` when absent; `accept`; activity "<title>: save folder added"; rescan) and `reject_save_folder(key: String, path: PathBuf) -> LibraryPayload` (`reject`; return `library()`).
  - TS: `SaveSuggestion { path; reason: 'steam' | 'played' | 'name'; fileCount; size; lastModified: string | null }`, `GameView.suggestions: SaveSuggestion[]`, `api.useSaveFolder(key, path)`, `api.rejectSaveFolder(key, path)`.
  - `locationStatus(game)` returns `'Maybe found · check'` when no roots and suggestions exist.
  - `REASON_TEXT = { steam: 'Steam Cloud syncs these files', played: 'Changed while you played', name: 'Named like the game' }`.
- [ ] **Step 1: Write failing tests** in `SaveLocations.test.ts`: status with suggestions → `'Maybe found · check'`; `suggestionLine({fileCount: 12, size: 3.4 MB, lastModified})` → `'12 files · 3.4 MB · changed 2 h ago'`; mock: `useSaveFolder` turns a suggestion into a root, `rejectSaveFolder` removes it.
- [ ] **Step 2:** `npx vitest run` → FAIL.
- [ ] **Step 3:** Implement. Row: opened by default when it shows suggestions; each suggestion shows the path (mono), the line, the reason, **Use this folder** (primary, small) and **Not this one** (ghost). Empty with `canPlay(game)`: faint line "Press Play and Checkpoint watches where the game saves." Store listens to `saves-suggested` → info toast "Checkpoint found where <title> saves" / "Check it on the game's page." Mock: one game with no saves gets two suggestions. README: a "Finds the saves" paragraph for the new layers.
- [ ] **Step 4:** prettier, `npx tsc -b`, `npx vitest run`, `npm run build`, `cargo test --workspace` → all pass; Playwright check of the game page with suggestions on the mock (port 5199).
- [ ] **Step 5:** Commit "Confirm suggested save folders on the game page"; push.
