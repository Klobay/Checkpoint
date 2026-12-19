# Covers, detection, backup files, History, updates, removing games — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Ship the seven changes in the spec as one branch.

**Architecture:**
- Detection and bundle logic live in `checkpoint-core`, with fixture tests.
- Network, updater and dialogs live in the Tauri shell.
- The UI uses the existing api/store/mock layers.

**Tech Stack:** Rust (checkpoint-core, Tauri 2 shell, reqwest, zip), React 19 + motion/react, Vitest.

**Spec:** `docs/superpowers/specs/2026-12-18-covers-detection-updates-design.md`

## Global Constraints

- Push only to `claude/dazzling-knuth-7f6u6n`.
- DESIGN.md: black and orange. Inter for UI. Motion 120–220 ms unless DESIGN.md lists an exception. Respect reduced motion.
- Every error message tells the user what to do.
- Never touch save files or backups when removing a game.
- Only a game name or store ID leaves the PC for covers.

## Review Focus

1. **A real install whose only `.exe` is in a `bin\x64` or `Binaries\Win64` folder.** It must still count as installed. Covered by the depth-3+ walk; test `game_with_exe_in_binaries_counts_installed`.
2. **A Steam appmanifest for an update in progress (`StateFlags` 6 = installed + update required).** It is still installed. Test `steam_update_pending_still_installed`.
3. **A bundle whose game slugs collide** (two games with the same title). Names get a `-2` suffix. Test `bundle_names_are_unique`.
4. **Removing a game that only exists in History.** It disappears from the Library, and its backups stay listed in History. Test `removed_permanent_hides_vault_only`.
5. **An offline cover lookup.** It must not write a "nothing found" marker. Covered in `art.rs` by only writing markers on HTTP 404 or an empty search.

---

### Task 1: Install detection (core)

**Files:** `crates/checkpoint-core/src/detect/{mod,steam,epic,gog,uninstall,folders,ubisoft}.rs`, `detect/tests.rs`, `src/lib/format.ts`

- [ ] **Tests:**
  - `leftover_folder_is_not_installed`
  - `game_with_exe_in_binaries_counts_installed`
  - `steam_requires_fully_installed_flag`
  - `steam_update_pending_still_installed`
  - `folder_scan_labels_launcher_by_path`
  - `uninstall_matches_by_display_name`
  - `ubisoft_registry_install_found`
- [ ] **Implement:**
  - `pub fn has_program(dir: &Path) -> bool` (walk depth 4, skip listed folders and exes).
  - `StateFlags & 4`.
  - `ubisoft::detect`.
  - `store_for_path(&Path) -> Store`.
  - Display-name fallback via `idx.by_title(strip_marks(name))`.
  - Extra DRIVE_FOLDERS.
- [ ] **Scan report:** `detect_installed_with_report(..) -> (Vec<InstalledGame>, Vec<String>)`; `library::scan` returns the report lines; the shell writes `scan-report.txt`.
- [ ] **Label:** `other` group is "Other".
- [ ] Run `cargo test -p checkpoint-core`. Commit.

### Task 2: Removing games (core + shell + UI)

**Files:** `library.rs` (Store `load_removed`/`save_removed`, `RemovedGame`), `state.rs`, `commands.rs` (`remove_game`, `list_removed`, `restore_removed`), api types/index/mock, `GamePage.tsx`, new `components/HoldButton.tsx`, new `screens/Game/RemoveDialog.tsx`, `Settings.tsx`, CSS.

- [ ] **Core tests:**
  - `removed_permanent_is_filtered_from_scan`
  - `removed_permanent_hides_vault_only`
  - `adding_by_hand_clears_removed`
- [ ] **Implement:** a filter in `build_views`/scan; the non-permanent set lives in AppState memory and is cleared on full rescan.
- [ ] **UI:**
  - HoldButton: 900 ms fill. It calls `onHold`.
  - The dialog uses motion `layoutId` with the button.
  - Settings "Removed games" list.
- [ ] Run `cargo test`, `npx tsc -b` and `npx vitest run`. Commit.

### Task 3: Backup bundle file + Import

**Files:** new `crates/checkpoint-core/src/bundle.rs` (+ tests), `batch.rs`, `commands.rs`, `Backup.tsx`, `Import.tsx`, api, mock, settings `backup_dir`.

- [ ] **Tests:**
  - `bundle_roundtrip_lists_games_and_settings`
  - `bundle_names_are_unique`
  - `open_detects_bundle_vs_single`
- [ ] **Implement:**
  - `write_bundle(dest, games: &[(ArchiveGame, PathBuf)], settings: Option<&[u8]>, machine) -> Result<BundleInfo>`
  - `read_bundle(path) -> Result<BundleInfo>`
  - `extract_game(path, file, dest)`
  - `is_bundle(path)`
- [ ] **Shell:**
  - `backup_games` takes `dest: Option<PathBuf>`; it writes the bundle after the vault backups.
  - `inspect_bundle`, `extract_bundle_game`, `restore_bundle_settings`.
- [ ] **UI:**
  - "Save to" row with "Change…" (save dialog).
  - Import shows the bundle's game list.
- [ ] Run `cargo test`, `npx tsc -b` and `npx vitest run`. Commit.

### Task 4: History rename + database on launch

- [ ] **Rename:** visible "Vault" strings become "History" (Sidebar, Vault.tsx, Settings, toasts, mock, README, DESIGN.md). Update tests that assert the strings.
- [ ] **Database:** call `manifest_update::update(state, false)` at launch with the 7-day rule removed when not forced. The button reads "Check for database updates".
- [ ] Commit.

### Task 5: App updates

- [ ] **Shell:**
  - `tauri-plugin-updater` and `tauri-plugin-process`.
  - Commands `check_update -> Option<UpdateInfo>` and `install_update` (emits "update-progress").
  - Only active when `plugins.updater.pubkey` is non-empty.
  - Settings `auto_update_check` (default true).
  - Capability permissions.
- [ ] **UI:**
  - store `update`, auto check;
  - Sidebar dot plus version;
  - Settings › About section;
  - the mock reports v0.2.0.
- [ ] **Release:** `.github/workflows/release.yml` and `docs/RELEASING.md`.
- [ ] Commit.

### Task 6: Covers online

- [ ] **`art.rs`:**
  - resolver chain from the spec;
  - `title_matches(a, b)` unit tests;
  - custom cover commands `set_cover(key, path)` and `clear_cover(key)`.
- [ ] **UI:**
  - every game requests `art://` (not only those with art or a Steam ID);
  - Settings copy;
  - game page "Change cover…".
- [ ] **Verify** against the live endpoints when the network allows. Commit.

### Final

- [ ] `cargo test --workspace`, `npx vitest run`, `npm run build`, `keys.js`, screenshots. Push.
