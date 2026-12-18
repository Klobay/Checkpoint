# Checkpoint Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Ship a Tauri 2 Windows app that detects games, finds their saves, keeps versioned portable backups, and restores them safely, with a carousel-first UI.

**Architecture:** All logic lives in the pure-Rust `checkpoint-core` crate (tested on Linux with a fake `Platform`). `src-tauri` is a thin shell exposing commands/events. The React UI talks to a typed `api` module that uses Tauri `invoke` in the app and a mock backend in the browser.

**Tech Stack:** Rust 1.97, Tauri 2, serde/serde_json/serde_yaml, zip, sha2, glob, walkdir, flate2, chrono, winreg (Windows), reqwest (native-tls); React 19, TypeScript, Vite, motion, lucide-react, @fontsource (Inter, Press Start 2P, JetBrains Mono); Vitest; Playwright.

**Spec:** `docs/superpowers/specs/2026-12-18-checkpoint-design.md` (+ `DESIGN.md`)

## Global Constraints

- Palette exactly as DESIGN.md tokens; no other accent colors.
- Press Start 2P only for wordmark, tiny section markers, art-less tile monograms.
- Motion 120–220 ms, easing `cubic-bezier(0.2, 0.8, 0.2, 1)`; reduced-motion → opacity only.
- Radii 8–12 px; no glassmorphism, no heavy gradients.
- Archive format version `1`; file extension `.checkpoint`; manifest file `manifest.json`; files under `files/<rootIndex>/`.
- Default vault `Documents\Checkpoint\Vault`; retention default 10 unpinned; schedule default 6 h; safety backups pinned 30 days.
- Offline-first: bundled `manifest.slim.json.gz`, bundled fonts.

## Review Focus

1. Paths with spaces/non-ASCII or Documents redirected (OneDrive) — templatize then expand must round-trip. → Task 2 test `templatize_roundtrip_unicode_and_redirected_documents`.
2. Malicious/corrupt archive with `../` entries — must be rejected, nothing written. → Task 5 test `rejects_path_traversal_entries`.
3. Restore failing mid-way (unwritable target) — stops, earlier files intact or replaced atomically, safety backup available for undo. → Task 7 test `apply_stops_on_error_and_undo_restores_original`.
4. Vault folder missing/disconnected — clear error, no panic, re-created when parent exists. → Task 6 test `vault_open_reports_missing_drive`.
5. Game with zero save files — no empty archive is written; status "no saves". → Task 6 test `backup_with_no_files_errors_without_writing`.

---

### Task 1: Workspace scaffold
**Files:** `Cargo.toml` (workspace), `crates/checkpoint-core/{Cargo.toml,src/lib.rs}`, `src-tauri/*` (Tauri 2 app, identifier `app.checkpoint.desktop`, decorations off, 1280×800, min 1024×680), `package.json`, `vite.config.ts`, `tsconfig.json`, `index.html`, `src/main.tsx`.
- [ ] `cargo test -p checkpoint-core` passes (empty), `npm run build` passes, `cargo build -p checkpoint` passes on Linux.
- [ ] Commit.

### Task 2: Paths — placeholders, globs, templatize
**Files:** `crates/checkpoint-core/src/paths.rs`
**Produces:** `struct PathContext { home, app_data, local_app_data, local_app_data_low, documents, public, program_data, win_dir, os_user, root: Option<PathBuf>, game: Option<String>, base: Option<PathBuf> }`; `fn expand(template:&str, ctx:&PathContext) -> Option<String>` (None when a needed placeholder is unset; `<storeUserId>`→`*`); `fn resolve_glob(pattern:&str) -> Vec<PathBuf>`; `fn templatize(abs:&Path, ctx:&PathContext) -> String` (longest-prefix match, case-insensitive on Windows-style paths); `fn split_static_prefix(pattern:&str) -> (PathBuf, Option<String>)`.
- [ ] Tests: `expands_known_placeholders`, `missing_base_returns_none`, `store_user_id_becomes_glob`, `templatize_prefers_longest_prefix` (LocalLow beats LocalAppData beats home), `templatize_roundtrip_unicode_and_redirected_documents`.
- [ ] Implement, pass, commit.

### Task 3: Manifest — slim model, conversion, indexes
**Files:** `crates/checkpoint-core/src/manifest.rs`, `crates/checkpoint-core/src/bin/slim-manifest.rs`, `src-tauri/resources/manifest.slim.json.gz`
**Produces:** `struct SlimGame { files: Vec<SlimFile>, registry: Vec<String>, install_dirs: Vec<String>, steam: Vec<u32>, gog: Vec<u64> }`, `struct SlimFile { path: String, store: Option<String> }`; `struct Manifest { games: BTreeMap<String, SlimGame> }` with `from_ludusavi_yaml(&str)`, `load_gz(&Path)`, `save_gz(&Path)`, and `ManifestIndex::new(&Manifest)` with `by_steam(u32)`, `by_gog(u64)`, `by_install_dir(&str)`, `search(&str, limit) -> Vec<&str>`; `fn normalize_name(&str) -> String` (lowercase, alnum only).
- Keep only Windows file entries tagged `save` (config dropped) or with no `when` os, and HKCU registry keys; skip games left empty; resolve `alias` entries away.
- [ ] Tests: `parses_sample_yaml_and_filters_windows_saves`, `index_matches_install_dir_case_and_punctuation_insensitive`, `steam_extra_ids_indexed`.
- [ ] Generate bundled resource from real manifest; commit.

### Task 4: Platform + detection
**Files:** `crates/checkpoint-core/src/platform.rs` (trait `Platform { fn path_context_base(&self)->PathContext; fn reg_str(&self, hive:Hive, key:&str, value:&str)->Option<String>; fn reg_subkeys(&self, hive:Hive, key:&str)->Vec<String>; fn fixed_drives(&self)->Vec<PathBuf>; fn machine_name(&self)->String }`, `WindowsPlatform` under `cfg(windows)`, `FakePlatform` for tests), `src/detect/{mod.rs,steam.rs,vdf.rs,epic.rs,gog.rs,uninstall.rs,folders.rs,saves.rs}`
**Produces:** `struct InstalledGame { key: String, title: String, store: Store, store_id: Option<String>, install_dir: PathBuf, root: PathBuf, art: Option<PathBuf> }`; `enum Store { Steam, Epic, Gog, Ea, Ubisoft, BattleNet, Xbox, Other, Manual, SavesOnly }`; `fn detect_installed(p:&dyn Platform, idx:&ManifestIndex, m:&Manifest, extra_roots:&[PathBuf]) -> Vec<InstalledGame>`; `struct SaveRoot { template: String, path: PathBuf }`, `struct SaveSet { roots: Vec<SaveRoot>, files: Vec<SaveFile{root:usize, rel:String, abs:PathBuf, size:u64, modified:DateTime<Utc>}>, registry_keys: Vec<String> }`; `fn find_saves(game:&SlimGame, ctx:&PathContext) -> SaveSet`; `fn detect_saves_only(m:&Manifest, ctx:&PathContext, skip:&HashSet<String>) -> Vec<(String, SaveSet)>`.
- [ ] Tests on temp-dir fixtures: `vdf_parses_libraryfolders`, `steam_detects_appmanifest_and_art_both_layouts`, `epic_item_parsed`, `gog_registry_matched_by_id`, `folder_scan_matches_nonstandard_install`, `find_saves_resolves_globs_and_roots`, `saves_only_finds_uninstalled_game`.
- [ ] Implement, pass, `cargo check --target x86_64-pc-windows-msvc -p checkpoint-core`, commit.

### Task 5: Archive format
**Files:** `crates/checkpoint-core/src/archive.rs`
**Produces:** `struct ArchiveManifest { format:u32, app:String, created:DateTime<Utc>, game: ArchiveGame{key,title,steam:Option<u32>,gog:Option<u64>}, label:Option<String>, source: ArchiveSource{machine,store}, roots: Vec<ArchiveRoot{template,original}>, files: Vec<ArchiveFile{root,path,size,modified,sha256}>, registry: Option<serde_json::Value> }`; `fn write_archive(dest:&Path, meta: ArchiveMeta, saves:&SaveSet, progress:&dyn Fn(u64,u64)) -> Result<ArchiveManifest>` (writes `*.partial` then renames); `fn read_manifest(path:&Path) -> Result<ArchiveManifest>`; `fn extract_file(archive:&Path, file:&ArchiveFile, dest:&Path) -> Result<()>` (verifies sha256); `fn verify(path)->Result<()>`.
- [ ] Tests: `roundtrip_preserves_files_and_hashes`, `rejects_path_traversal_entries`, `detects_corruption_via_hash`.
- [ ] Commit.

### Task 6: Vault
**Files:** `crates/checkpoint-core/src/vault.rs`
**Produces:** `struct Vault { root: PathBuf }` with `open(root) -> Result<Vault>`, `backup(game_key, title, ids, saves:&SaveSet, label, pinned, kind: BackupKind{Manual,Scheduled,Safety}, machine, store) -> Result<BackupEntry>`, `list() -> Result<Vec<BackupEntry>>` (rebuild index from archives when `index.json` missing/stale), `set_label`, `set_pinned`, `delete(id)`, `apply_retention(keep:usize) -> Vec<String>`, `import(path) -> Result<BackupEntry>`, `fingerprint(&SaveSet) -> String`; `struct BackupEntry { id, game_key, title, path, created, size, file_count, label, pinned_until: Option<DateTime>, pinned: bool, kind, fingerprint }`.
- [ ] Tests: `backup_creates_archive_and_index`, `index_rebuilt_from_archives`, `retention_keeps_pinned_and_latest_n`, `vault_open_reports_missing_drive`, `backup_with_no_files_errors_without_writing`.
- [ ] Commit.

### Task 7: Restore
**Files:** `crates/checkpoint-core/src/restore.rs`
**Produces:** `enum FileStatus { New, Identical, DiskNewer, DiskOlder, Different, Extra }`; `struct RestorePlan { archive: PathBuf, game_key, roots: Vec<PlannedRoot{template, target: PathBuf, resolved: bool}>, items: Vec<PlanItem{root, rel, status, archive_size, disk_size:Option<u64>, archive_modified, disk_modified:Option<..>}>, overwrites: usize }`; `fn plan(archive:&Path, ctx:&PathContext, overrides:&HashMap<usize,PathBuf>) -> Result<RestorePlan>`; `fn apply(plan:&RestorePlan, vault:&Vault, safety:bool, remove_extra:bool, progress) -> Result<RestoreOutcome{written, skipped, safety_backup: Option<BackupEntry>}>` (safety forced true if `overwrites>0`); `fn undo(outcome_safety:&BackupEntry, vault, ctx) -> Result<()>`.
- [ ] Tests: `plan_classifies_new_identical_newer_older`, `apply_writes_atomically_and_creates_safety_backup`, `apply_stops_on_error_and_undo_restores_original`, `unresolved_root_requires_override`.
- [ ] Commit.

### Task 8: Library state
**Files:** `crates/checkpoint-core/src/library.rs`
**Produces:** `struct Settings { vault_dir, scan_roots: Vec<PathBuf>, schedule_hours: Option<u32> (Some(6)), retention: usize (10), download_art: bool (true), tray: bool (false) }`; `struct CustomGame { key, title, save_dirs: Vec<PathBuf>, install_dir: Option<PathBuf> }`; `struct ActivityEntry { id, at, kind: ActivityKind{Scan,Backup,Restore,Import,Error}, title, detail, ok:bool }`; `struct Store { dir }` with `load_settings/save_settings`, `load_custom/save_custom`, `push_activity` (cap 500), `activity()`, `load_scan_cache/save_scan_cache`; `struct GameView` (what the UI gets): `{ key, title, store, store_id, installed, install_dir, art_url_key, roots: Vec<String>, size, file_count, last_modified, last_backup: Option<DateTime>, backup_count, status: GameStatus{Protected, NeverBackedUp, Changed, NoSaves, NotInstalled} }`; `fn build_library(...) -> Vec<GameView>`.
- [ ] Tests: `status_changed_when_fingerprint_differs`, `custom_game_templatized_and_included`.
- [ ] Commit.

### Task 9: Tauri shell
**Files:** `src-tauri/src/{main.rs,lib.rs,commands.rs,state.rs,art.rs,scheduler.rs,manifest_update.rs}`, `src-tauri/capabilities/default.json`, `src-tauri/tauri.conf.json`
**Commands (camelCase in JS):** `get_library`, `scan`, `backup_game(key,label)`, `backup_all_changed`, `list_backups`, `set_backup_label`, `set_backup_pinned`, `delete_backup`, `export_backup(id,dest)`, `inspect_archive(path) -> ImportPreview`, `plan_restore(archive, gameKey?, overrides)`, `apply_restore(plan, safety, removeExtra)`, `undo_restore(safetyId)`, `add_custom_game`, `remove_custom_game`, `search_manifest(q)`, `get_settings`, `save_settings`, `get_activity`, `open_path(path)`, `app_info`. Events: `progress {op, done, total, label}`, `library-updated`.
- `art://` protocol serves only art paths known to state; downloads Steam CDN art into cache when enabled.
- [ ] `cargo build -p checkpoint` (Linux) + `cargo check --target x86_64-pc-windows-msvc -p checkpoint-core`; commit.

### Task 10: UI foundation
**Files:** `src/styles/{tokens.css,base.css}`, `src/api/{types.ts,index.ts,mock.ts}`, `src/app/{App.tsx,TitleBar.tsx,Sidebar.tsx,Toasts.tsx,store.ts}`, `src/components/{Button.tsx,StatusChip.tsx,Dialog.tsx,Progress.tsx,Icon…}`, `src/lib/motion.ts`.
- [ ] Vitest: `api falls back to mock outside Tauri`, `formatRelative`. Commit.

### Task 11: Library screen
**Files:** `src/screens/Library/{Library.tsx,Carousel.tsx,GameTile.tsx,GameDetail.tsx,VersionList.tsx}`
- Keyboard: ←/→, Home/End, PageUp/PageDown(±5), Enter = back up selected, `/` & Ctrl+K focus search. Wheel→horizontal, drag-to-scroll, scroll-snap, never auto-advance.
- [ ] Playwright: arrow keys move selection and detail title updates; screenshot. Commit.

### Task 12: Restore wizard + Import
**Files:** `src/screens/Import/Import.tsx`, `src/features/restore/{RestoreWizard.tsx,PlanTable.tsx}`
- Steps `Identify → Destination → Review changes → Restore`; safety toggle disabled+on when overwrites>0; button "Restore N files"; done → "Undo restore".
- [ ] Playwright: wizard walks through mock import; screenshot. Commit.

### Task 13: Vault, Activity, Settings, Add game
**Files:** `src/screens/{Vault,Activity,Settings}/*.tsx`, `src/features/addGame/AddGameDialog.tsx`, `src/features/confirm/ConfirmDialog.tsx`
- [ ] Playwright screenshots of each; delete needs confirm. Commit.

### Task 14: CI, docs
**Files:** `.github/workflows/build.yml` (ubuntu: cargo test + npm test + build; windows: tauri-action build artifacts), `README.md`, `THIRD_PARTY.md`.
- [ ] Commit, push.
