# Custom installer Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A setup.exe in Checkpoint's own design that installs (and updates) the app by running the embedded NSIS installer silently.

**Architecture:** `installer/` Tauri crate embeds the NSIS setup via build.rs; pure Rust functions decide mode and arguments; a React page in `installer/ui/` reuses the app's components. `npm run release` chains the builds.

**Tech Stack:** Tauri 2, Rust, React 19, Vite, motion/react, winreg.

**Spec:** docs/superpowers/specs/2026-12-19-custom-installer-design.md

## Global Constraints

- Output name stays `Checkpoint_<version>_x64-setup.exe` (the app's updater matches `-setup.exe`).
- Must accept `/P /UPDATE /R` (sent by released 0.2.0) and treat it as update mode.
- DESIGN.md: black + orange, Inter, motion 120–220 ms, reduced motion respected.

## Review Focus

- Started with no payload (dev build): Install must fail with a clear message, not crash.
- A newer version already installed: NSIS exits 2; show "A newer version is already installed".
- Install folder containing spaces: `/D=` must be the last argument, unquoted.
- Closing the window while installing: blocked until NSIS returns.
- Fresh clone without `dist-installer/`: `cargo test --workspace` still builds.

---

### Task 1: Installer crate logic

**Files:** Create `installer/Cargo.toml`, `installer/build.rs`, `installer/tauri.conf.json`, `installer/capabilities/default.json`, `installer/src/main.rs`, `installer/src/setup.rs`; modify root `Cargo.toml` (member), `.gitignore` (`/dist-installer`).

**Interfaces — Produces (Tauri commands):** `setup_info() -> SetupInfo { version, update, default_dir }`, `pick_folder(current) -> Option<String>`, `install(dir: Option<String>) -> Result<(), String>`, `finish(desktop_shortcut: bool, open: bool)`.

- [ ] Tests in `setup.rs`: `is_update(&["/P","/UPDATE","/R"])` true, `is_update(&[])` false; `install_args(Some(r"D:\My Games\Checkpoint"), false) == ["/S", r"/D=D:\My Games\Checkpoint"]` (last, unquoted); `install_args(None, true) == ["/S","/UPDATE","/R"]`; `exit_message(2)` mentions "newer version"; `exit_message(1)` mentions "cancelled or failed".
- [ ] Run `cargo test -p checkpoint-setup` → fails (not defined), implement, → passes.
- [ ] Commit.

### Task 2: Installer window UI

**Files:** Create `installer/ui/index.html`, `installer/ui/main.tsx`, `installer/ui/Setup.tsx`, `installer/ui/setup.css`, `installer/ui/api.ts` (Tauri invoke, browser mock), `vite.installer.config.ts`; modify `package.json` (`build:installer`, `dev:installer`).

- [ ] Build `npm run build:installer` → `dist-installer/index.html`.
- [ ] Playwright against `vite --config vite.installer.config.ts`: welcome → Install → done; `?update` shows the updating state; screenshots look like the app.
- [ ] Commit.

### Task 3: Release script and docs

**Files:** Modify `scripts/release.mjs`, `docs/RELEASING.md`, `README.md`.

- [ ] `npm run release` builds app, `build:installer`, `cargo build --release -p checkpoint-setup` with `CHECKPOINT_PAYLOAD`, copies `target/release/checkpoint-setup.exe` to the setup name.
- [ ] `node scripts/release.mjs --no-build` with fake files → copies 2 files.
- [ ] `cargo test --workspace`, `npx tsc -b`, `npx vitest run`, `npm run build` green; commit; push.
