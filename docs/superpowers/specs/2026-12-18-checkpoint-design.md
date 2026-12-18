# Checkpoint — Design

Status: draft, awaiting approval · 2026-12-18
Visual reference: [`DESIGN.md`](../../../DESIGN.md) (palette, type, motion rules — binding).

## 1. Intent

Checkpoint is a Windows desktop app whose single promise is **"never lose a game save."**
It finds the games installed on a PC (including ones outside any launcher), knows where
each one keeps its saves, keeps versioned backups of them, and packs them into portable
archives that can be restored on another PC or another installation — safely, with a
preview of what will change and an automatic safety copy of whatever gets overwritten.

The game carousel is the face of the app: browsing your library should feel good, and
every tile should answer "is this game protected?" at a glance.

## 2. Goals, non-goals, anti-goals

**Goals**
- Detect games from Steam, Epic, GOG, EA app, Ubisoft Connect, Battle.net, Xbox/Game Pass,
  Windows "installed apps" entries, and arbitrary folders the user points at.
- Find save locations for detected games automatically; detect saves of games that are no
  longer installed.
- Manual fallback: add a game by name + save folder(s).
- Versioned backups per game, labelled, pinnable, with retention.
- Portable `.checkpoint` archives: export, import, identify, restore on any PC.
- Guided restore: identify → locate install → resolve save path → preview conflicts →
  safety backup → apply → undo.
- Scheduled background backups of games whose saves changed.

**Non-goals (v1)**: cloud sync, accounts, auto-backup on game exit (process watching),
console saves, macOS/Linux builds (code stays portable, but only Windows is shipped).

**Anti-goals** — it fails even if it "works" when:
- a restore overwrites a save without a preview and a safety copy;
- an archive from one PC can't be restored on another because it stored absolute paths;
- the UI reads as retro/terminal/arcade-cabinet instead of a modern app with a retro accent.

## 3. Constraints

- Stack: **Tauri 2 + Rust** backend, web frontend (user's decision).
- Windows target uses WebView2. Development/CI in this repo happens on Linux, so all
  Windows-only code (registry, known folders) sits behind a trait with a fake for tests.
- Offline-first: the app must work with no network (bundled save-path database, bundled
  fonts, local Steam artwork).
- No secrets / API keys required.

## 4. Approaches considered

| Approach | Trade-off | Decision |
|---|---|---|
| Electron + React | Easiest to run & test fully on Linux; ~150 MB installs, Node backend | Rejected by user |
| **Tauri 2 + Rust + React** | ~10 MB installs, fast native file/zip/hash work, typed commands; WebView differs per OS (WebView2 on Windows) | **Chosen by user** |
| .NET WinUI 3 | Most native look; cannot be built or tested from this Linux workspace | Rejected |

Save-path knowledge:

| Option | Trade-off | Decision |
|---|---|---|
| **Ludusavi manifest** (MIT, ~53k titles, ~22k with save paths, data from PCGamingWiki) | Large YAML (17 MB) → slim it to Windows-relevant data, bundle it, refresh weekly | **Chosen** |
| Hand-curated list | Tiny, but covers a few hundred games at best | Rejected |

## 5. Architecture

```
checkpoint/
├─ crates/checkpoint-core/     pure Rust library — all logic, fully unit-tested on Linux
│   ├─ manifest/   slim manifest model, loader, updater, name/installDir/steam-id indexes
│   ├─ env/        Platform trait: known folders, registry reads, drives (Windows impl + fake)
│   ├─ paths/      placeholder expansion (<home>, <winAppData>, <base>, <root>, <storeUserId> …),
│   │              glob resolution, and "templatize" (absolute path → portable template)
│   ├─ detect/     launcher scanners → InstalledGame; save scanner → SaveSet per game
│   ├─ archive/    .checkpoint format (zip + manifest.json), write/read/verify
│   ├─ vault/      backup store, versions, labels, pins, retention, index rebuild
│   ├─ restore/    plan (conflict diff) + apply (safety backup, atomic writes, undo)
│   └─ library/    persisted state: custom games, settings, scan cache, activity log
├─ src-tauri/                  thin Tauri shell: commands, events, scheduler, art:// protocol
├─ src/                        React + TypeScript + Vite UI
└─ tools/slim-manifest/        dev tool: ludusavi YAML → bundled slim JSON (gz)
```

### 5.1 Save-path database
- `tools/slim-manifest` converts the Ludusavi YAML into `manifest.slim.json.gz`: only
  entries with Windows save/config files or registry keys, plus `installDir`, `steam.id`,
  `gog.id`, `steamExtra`/`gogExtra`, `alias`. Bundled as a Tauri resource.
- At runtime the app checks GitHub weekly (ETag), downloads the YAML, re-slims in Rust,
  caches it in app data. Failure is silent and harmless.
- Ludusavi MIT notice shown in Settings → About and in `THIRD_PARTY.md`.

### 5.2 Placeholders (Windows)
`<home>`=%USERPROFILE% · `<winAppData>`=%APPDATA% · `<winLocalAppData>`=%LOCALAPPDATA% ·
`<winLocalAppDataLow>`=`<home>\AppData\LocalLow` · `<winDocuments>`=Documents known folder ·
`<winPublic>`, `<winProgramData>`, `<winDir>`, `<osUserName>` from environment ·
`<root>`=store library root · `<game>`=install folder name · `<base>`=full install path ·
`<storeUserId>`=`*` (glob). Paths may contain `*` globs.

### 5.3 Detection
Each scanner yields `InstalledGame { title, store, store_id?, install_dir, root, art? }`.
- **Steam**: registry `SteamPath` → `libraryfolders.vdf` → `appmanifest_*.acf`. Match by app id
  (incl. `steamExtra`). Art from `appcache/librarycache` (both the old flat and the newer
  per-app folder layouts).
- **Epic**: `%ProgramData%\Epic\EpicGamesLauncher\Data\Manifests\*.item` (JSON).
- **GOG**: registry `HKLM\SOFTWARE\WOW6432Node\GOG.com\Games\*` → match by GOG id.
- **EA / Ubisoft / Battle.net / others**: Windows Uninstall registry keys with an
  `InstallLocation` → match folder name against manifest `installDir`.
- **Xbox / Game Pass**: `<winLocalAppData>\Packages\…\SystemAppData\wgs` entries from the
  manifest; backed up as-is; UI warns restore is reliable only on the same PC + account.
- **Folder scan (non-standard installs)**: user-listed roots plus auto-found
  `X:\Games`, `X:\SteamLibrary`, `X:\GOG Games`, `X:\Epic Games`, `X:\XboxGames` on every
  fixed drive; depth ≤ 2; folder names matched against `installDir` (case/punctuation-insensitive).
- **Saves-only**: every manifest entry whose save paths don't need `<base>`/`<root>` is checked
  for existing files, so uninstalled games with surviving saves appear (status "Not installed").
- Dedupe by manifest key; a game can have several sources.
- Registry-based saves (`HKCU\…`) are exported to `.reg`-equivalent JSON in the archive and
  re-imported on restore.

### 5.4 Archive format (`.checkpoint`)
A zip (deflate):
```
manifest.json
files/<rootIndex>/<relative path…>
registry.json            (optional)
```
`manifest.json`:
```json
{
  "format": 1, "app": "Checkpoint 0.1.0", "created": "2026-12-18T10:12:00Z",
  "game": { "key": "Hollow Knight", "title": "Hollow Knight", "steam": 367520, "gog": 1308320804 },
  "label": "Before final boss", "source": { "machine": "DESKTOP-1", "store": "steam" },
  "roots": [ { "template": "<winLocalAppDataLow>/Team Cherry/Hollow Knight",
               "original": "C:\\Users\\a\\AppData\\LocalLow\\Team Cherry\\Hollow Knight" } ],
  "files": [ { "root": 0, "path": "user1.dat", "size": 12034, "modified": "…", "sha256": "…" } ]
}
```
Roots are stored as templates, so a restore re-resolves them on the target machine.
Custom (manual) folders are "templatized" by replacing the longest known prefix
(APPDATA, Documents, …) with its placeholder.

### 5.5 Vault
- Default `Documents\Checkpoint\Vault`, configurable (e.g. another drive or a synced folder).
- `Vault/<game-slug>/<yyyyMMdd-HHmmss>-<shortid>.checkpoint`. The archive is the source of
  truth; `index.json` is a cache rebuilt by scanning if missing.
- Retention: keep last N (default 10) unpinned versions per game. Safety backups are
  auto-pinned for 30 days.
- Skip a backup when the save fingerprint (paths + sizes + mtimes) equals the latest one.

### 5.6 Restore
1. **Identify** the game from `manifest.json` (key → steam/gog id → title fuzzy match).
2. **Locate** install via current detection; if absent: restore to the resolved default
   path, pick a folder manually, or keep the archive in the vault.
3. **Resolve** each root template → target path; user can override any root.
4. **Plan**: per file `New | Identical (hash) | DiskNewer | DiskOlder | Different`; plus
   files on disk that aren't in the archive (`Extra`, kept by default, option to remove).
5. **Safety backup** of every file that would be overwritten/removed — on by default,
   cannot be turned off when the plan overwrites anything.
6. **Apply**: write to temp file in the same folder → fsync → rename. Stop on first error and
   offer "Undo" from the safety backup.
7. **Done**: summary + "Undo restore".

### 5.7 Background work
- Scan on launch (cached result shown immediately, refreshed in the background).
- Scheduler (default: every 6 h, only changed games; settings: off / 1 h / 6 h / daily).
- Long operations emit progress events; UI shows a compact progress tray.
- Optional system-tray residency (setting, default off).

## 6. UI design

Shell: custom title bar (drag region + Windows caption buttons) · 232 px sidebar with the
`CHECKPOINT` wordmark in Press Start 2P · content area.

Navigation: **Library · Vault · Import · Activity · Settings**.

### 6.1 Library (home)
```
┌ CHECKPOINT ────┬───────────────────────────────────────────────┐
│ ▸ Library      │ LIBRARY                [Scan] [Add game] [Import] │
│   Vault        │ 42 games · 37 protected · 3 need backup         │
│   Import       │ All · Needs backup · Steam · Epic · GOG · Other  │
│   Activity     │  ┌──┐ ┌──┐ ╔════╗ ┌──┐ ┌──┐   carousel          │
│   Settings     │  │  │ │  │ ║ART ║ │  │ │  │                    │
│                │  └──┘ └──┘ ╚════╝ └──┘ └──┘                    │
│ Vault 3.2 GB   │ ─ Hollow Knight ─────────────────────────────── │
│ Scanned 5m ago │ C:\…\Hollow Knight (mono) · 1.2 MB · 6 files     │
│                │ [Back up now]  [Restore…]  [Export]  [Open folder]│
│                │ Versions: ● Today 10:12 · ● Yesterday · …        │
└────────────────┴─────────────────────────────────────────────────┘
```
- **Carousel**: 2:3 cover tiles (~180×270). Selected tile: full scale, 2px orange ring,
  slight lift; neighbours 0.94 scale + dimmed. Scroll-snap, wheel → horizontal, drag,
  ←/→, Home/End, PageUp/PageDown, Enter = back up, `/` or Ctrl+K = search. Never auto-advances.
- Status chip on each tile: `● Backed up 2h ago` (success), `▲ Never backed up` (warning),
  `▲ Changed since backup` (warning), `○ No saves found` (muted), `Not installed` (info).
- Tiles without art: dark surface, large monogram in Press Start 2P, title in Inter.
- **Detail panel** below the carousel for the selected game: save roots (JetBrains Mono),
  size/file count/last modified, actions, versions timeline (label, time, size, pin,
  restore, export, delete).

### 6.2 Vault
All backups grouped by game; filter/search; storage used; per-version actions; vault
location shortcut.

### 6.3 Import
Drop zone + "Choose archive…" → restore wizard (6.5). Also handles multi-archive drops.

### 6.4 Activity
Chronological list of scans, backups, restores, errors — each with status icon and details.

### 6.5 Restore wizard (modal sheet, stepper)
`Identify → Destination → Review changes → Restore`. Review step shows the file table with
status badges and counts; safety backup toggle; primary button reads e.g. "Restore 14 files".

### 6.6 Settings
Vault location · scan folders · scheduled backups · retention · artwork download from
Steam CDN (on by default; uses the Steam app id only) · manifest updates · about/licences.

### 6.7 Add game dialog
Name (autocomplete from manifest) · save folder(s) · optional install folder.

### 6.8 Visual + motion rules (from DESIGN.md)
- Tokens exactly as DESIGN.md; Inter for UI, Press Start 2P only for wordmark, tiny section
  markers, and art-less tile monograms; JetBrains Mono for paths/hashes/timestamps.
- Radii 8–12 px, thin borders, no glass, no heavy gradients, orange only for key action,
  selection and focus.
- Motion 120–220 ms, `cubic-bezier(0.2, 0.8, 0.2, 1)`:
  tile scale/brightness on selection; detail panel crossfade + 4 px slide; page fade +
  6 px slide; dialog fade + scale 0.98→1; list items stagger 20 ms (max 8);
  progress bars ease; success check stroke-draw; toasts slide up 8 px.
- `prefers-reduced-motion`: transforms removed, opacity only.
- Visible focus ring (2 px orange, 2 px offset) on every interactive element.

## 7. Testing

- `checkpoint-core`: unit tests for placeholder expansion/templatize, VDF/ACF/Epic parsing,
  matching, archive round-trip + hash verify, restore planning, safety backup + undo,
  retention — using temp dirs and a fake `Platform`.
- Tauri crate: compiles on Linux; `cargo check --target x86_64-pc-windows-msvc` for
  Windows-only code.
- UI: Vite dev mode with a mock backend (same command interface) → Playwright screenshots
  and keyboard-navigation tests.
- CI: GitHub Actions — Linux tests + Windows build producing the installer (`tauri-action`).
- Manual: one run on a real Windows PC to verify launcher detection.

## 8. Left to the builder
Exact component breakdown, state library (plain React state + a small store), icon set
(Lucide), error copy wording, dedupe heuristics details, fuzzy-match thresholds.
