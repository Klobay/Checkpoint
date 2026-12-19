# Custom installer: design

## Intent

The setup file people download should look like Checkpoint itself (black, orange, Inter, the
app's buttons and motion) instead of the grey NSIS wizard. It is the first thing a new user sees.

## Goals

- One small window in the app's design: Install, a progress state, a done state.
- The same file keeps working for in-app updates (`-setup.exe /P /UPDATE /R` from every
  released version, including 0.2.0).
- Building stays one command: `npm run release`, uploading the same 2 files.

## Non-goals

- Restyling the uninstaller (Windows Settings › Apps keeps the standard one).
- Installing WebView2 (Windows 10 and 11 have it).
- Code signing.

## Approaches

1. **Restyle the NSIS wizard** (icon, header and sidebar images). Cheap, but it still looks like
   a classic Windows wizard. Rejected: doesn't meet the intent.
2. **Custom NSIS pages (nsDialogs).** Still Win32 controls and fonts, a lot of NSIS script.
   Rejected.
3. **A small Tauri window that carries the real installer** and runs it silently. Looks exactly
   like the app by reusing its components and styles; NSIS still does the actual install, so
   shortcuts, the uninstaller and update flags behave as before. **Chosen** (approved).

## Design

- New workspace member `installer/` (crate `checkpoint-setup`), a Tauri app with one frameless
  520×360 window, its UI in `installer/ui/` (React, built by Vite to `dist-installer/`), reusing
  `Button`, `ProgressButton` and the app's CSS tokens.
- The NSIS setup is embedded at build time from `CHECKPOINT_PAYLOAD` (`include_bytes!` of a copy
  made by `build.rs`; empty when unset, and then Install says the setup was built without the app).
- **Install mode** (no `/UPDATE` argument):
  - Welcome: logo, "Back up and restore your game saves", version, orange **Install**, small
    "Install to…" link (folder picker; default is the previous install location from the registry,
    else `%LOCALAPPDATA%\Checkpoint`).
  - Installing: the Install button becomes its progress bar (unknown amount), "Installing…".
    Runs `payload /S [/D=<dir>]`. Close is disabled meanwhile.
  - Done: "Checkpoint is installed", **Open Checkpoint**, ticked "Create a desktop shortcut"
    (NSIS makes one in silent mode; unticking deletes `Desktop\Checkpoint.lnk` on finish).
  - Failure: plain message by exit code (2 = a newer version is already installed), **Close**.
- **Update mode** (`/UPDATE` among the arguments): a compact "Updating Checkpoint to vX…" state
  starts at once, runs `payload /S /UPDATE /R` (NSIS restarts Checkpoint), then closes.
- The app's path for **Open Checkpoint** comes from
  `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Checkpoint` › `DisplayIcon`.
- `npm run release` builds the app, then the installer UI, then
  `cargo build --release -p checkpoint-setup` with `CHECKPOINT_PAYLOAD` set, and copies it to
  `release\v<version>\Checkpoint_<version>_x64-setup.exe`.

## Left to the builder

Exact copy, spacing and motion within DESIGN.md; error wording; how the placeholder UI is
provided when `dist-installer/` doesn't exist (so `cargo test --workspace` builds on a fresh clone).
