# History storage Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Store each save file once in the history folder, thin old versions, and show storage with a Free up space action.

**Architecture:** New `objects` module (content-addressed zlib blobs). Vault versions become manifest-only archives (format 2) read through the same `ArchiveReader`. Exports and bundles rebuild standalone archives.

**Tech Stack:** Rust (checkpoint-core, src-tauri), React/TypeScript.

**Spec:** docs/superpowers/specs/2026-12-19-vault-storage-design.md

## Global Constraints

- Standalone archives keep `format: 1`; stored versions use `format: 2` with `store: "objects"`.
- Objects live at `<vault>/objects/<first two hex>/<sha256>`; temp files at `<vault>/objects/tmp-*`.
- Cleanup grace: objects modified in the last hour are never removed.
- Thinning: newest `keep` per save; extras aged 1–7 days: newest per day; 7–35 days: newest per week; others dropped. Protected entries never dropped.
- Backup page pruning keeps the newest 3 files named `Checkpoint backup YYYY-MM-DD[ (n)].checkpoint` in the folder written.

## Review Focus

- A version referencing an object that another version also uses: deleting one must not break the other.
- A damaged standalone archive during carry-over stays untouched and readable as before.
- A stored version copied out of the vault by hand fails with a clear message, not a crash.
- Export and Backup page files made from stored versions restore on a machine with no vault.
- An unreadable manifest in the vault stops cleanup from deleting anything.

### Task 1: Object store
**Files:** Create `crates/checkpoint-core/src/objects.rs`, `objects_tests.rs`; modify `lib.rs`.
**Produces:** `ObjectStore::new(dir)`, `put_file(&Path) -> Result<(String, u64)>`, `open(&str) -> Result<Box<dyn Read>>`, `size() -> u64`, `sizes(&HashSet<String>) -> u64`, `gc(&HashSet<String>, grace: std::time::Duration) -> Result<u64>`.
- [ ] Tests: same content stored once; read back equals input; gc keeps referenced and recent, removes old unreferenced.
- [ ] Implement, run `cargo test -p checkpoint-core objects`, commit.

### Task 2: Stored archives
**Files:** modify `archive.rs`, `archive_tests.rs`.
**Produces:** `write_stored_archive(dest, meta, saves, &ObjectStore, progress) -> Result<ArchiveManifest>`, `ArchiveReader::is_stored()`, `write_standalone(src, dest) -> Result<()>`, `convert_to_stored(path, &ObjectStore) -> Result<bool>`.
- [ ] Tests: stored archive round-trips through `extract_to`; standalone copy opens without the vault; stored archive outside a vault errors clearly; conversion skips a damaged archive.
- [ ] Implement, test, commit.

### Task 3: Vault on the store
**Files:** modify `vault.rs`, `vault_tests.rs`.
**Produces:** `Vault::objects()`, `compact() -> Result<usize>`, `gc() -> Result<u64>`, `usage()`, `storage() -> Result<Vec<GameStorage>>`, `free_up_space(keep) -> Result<u64>`, `thin(entries, keep, now) -> Vec<String>`.
- [ ] Tests: two backups of unchanged files share objects; delete keeps shared objects; thinning buckets; compact converts and keeps restore working.
- [ ] Implement, test, commit.

### Task 4: App wiring
**Files:** `src-tauri/src/{state,commands,batch,lib}.rs`, `bundle.rs`.
- [ ] Library size from `usage()`; carry-over at launch in the background; export and bundle use standalone copies; Backup page pruning; commands `storage_report`, `free_up_space`.
- [ ] `cargo test --workspace`, commit.

### Task 5: Storage view
**Files:** `src/api/*`, `src/screens/Settings/Settings.tsx`, styles.
- [ ] Storage block in History settings with per-game sizes and Free up space; note on thinning.
- [ ] `npx tsc -b`, `npx vitest run`, browser check, commit.
