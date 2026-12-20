# Console polish, game logos and a cleaner game page — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Game logos on wide art, a "⋯" menu on the game page, and a console mode with a smooth entrance, sounds, settings, a full-library grid and easy save switching; the installer refreshes Windows' icons.

**Architecture:** Logos are a third image kind on the existing `art://` scheme (`?logo`). Console sounds are synthesised with Web Audio in one module; console settings are new fields on the existing `Settings`. Console navigation stays pure functions in `navigation.ts`, driven by `ConsoleMode.tsx`.

**Tech Stack:** Tauri 2, Rust, React 19, TypeScript, motion/react, Vitest, Playwright (manual checks on the mock).

**Spec:** `docs/superpowers/specs/2026-12-20-console-polish-design.md`

## Global Constraints

- Black + orange (`--orange: #ff6a00`), Inter; motion 120–220 ms per step; reduced motion gets plain fades.
- Plain words in the UI: save, backup, backups folder.
- Prettier `--single-quote --print-width 160` on touched files only; Rust hand-formatted (~160 columns), never `cargo fmt`.
- File names in one folder must not differ only by letter case (Windows).

## Review Focus

- A game with no logo anywhere: only the name shows, no broken-image icon, no empty gap.
- Sounds when the webview has not had a user gesture yet (AudioContext suspended): no error, sound starts after the first press.
- Grid with fewer games than one row, or an empty tab: down does nothing, no crash.
- Leaving console mode while the entrance is still running: ends windowed, desktop visible.
- Backing up from the "⋯" menu: the user still sees that it is running and when it is done.

---

### Task 1: Logos in the backend

**Files:** Modify `crates/checkpoint-core/src/detect/steam.rs` (+ its tests), `src-tauri/src/art.rs`, `src-tauri/src/state.rs`, `src-tauri/src/commands.rs` (if `art_kind` parses kinds).

**Interfaces:** Produces `steam::find_logo(steam: &Path, appid: &str) -> Option<PathBuf>`; `art::Kind::Logo` (query `logo`, suffix `-logo`, cached as `.png`, served `image/png`); `AppState::logo_path(&self, key) -> Option<PathBuf>`.

- [ ] Test `steam_logo_comes_from_the_library_cache` (flat `<id>_logo.png` and folder `<id>/logo.png`) and `logo_is_asked_for_in_the_query`, `logo_is_kept_apart_from_cover_and_banner`. Run, see them fail.
- [ ] `library_image` takes the file extension into account (flat `{appid}_{name}.{jpg|png}`); `find_logo` uses name `logo`. `steam_image` Logo: asset format with `logo_2x.png`, `logo.png`, then CDN `logo.png`. GOG: `logo` field. Cache ext per kind.
- [ ] `cargo test --workspace` green; commit "Game logos from Steam and GOG".

### Task 2: Logos on the game page and in console mode

**Files:** Modify `src/api/{types,index,mock}.ts`, create `src/components/GameLogo.tsx`, modify `src/screens/Game/GamePage.tsx`, `src/styles/*.css`, `ConsoleMode.tsx`, `console.css`.

**Interfaces:** `api.logoUrl(key: string, version?: number): string`; `<GameLogo game className? />` renders nothing until loaded and nothing on error.

- [ ] Mock: `logoUrl` gives an SVG word-mark for games with art, `data:,missing` otherwise.
- [ ] Game page: the banner sits crisp across the top of the page (fading into black at the bottom), the logo over it on the left, the cover and the name/status/actions below with the name at the bottom-left of the art.
- [ ] Console: logo above the title on Home and the game screen.
- [ ] tsc + vitest green; Playwright look on the mock; commit "Game logos on the banner".

### Task 3: "⋯" menu on the game page

**Files:** Create `src/components/ActionMenu.tsx` (portal menu: items `{label, icon, run, disabled?}`, anchored to a button, keyboard nav like ImageMenu), modify `GamePage.tsx`, `PlayButton.tsx` (`ChangeProgram` becomes a hook `useChangeProgram(game)` → `{available, open, picker}`).

- [ ] Menu items: Back up now (shows "Backing up…" disabled while running; the ⋯ button shows a spinner; success/failure toast), Restore…, Add folder, Change program… (program games only). Visible buttons: Play, the status's own main action (Restore latest backup / Add save folder / Back up now when there is no Play), Remove, ⋯.
- [ ] tsc + vitest; Playwright: open menu by click and keyboard, run each item; commit "Game page actions in a ⋯ menu".

### Task 4: Console settings in the backend

**Files:** `crates/checkpoint-core/src/library.rs` (+ `library_tests.rs`), `src/api/types.ts`, `src/api/mock.ts`.

**Interfaces:** `Settings.console_sounds: bool = true`, `console_volume: u8 = 70` (0–100), `console_vibration: bool = true`, `console_clock: bool = true`; TS `consoleSounds`, `consoleVolume`, `consoleVibration`, `consoleClock`.

- [ ] Test `console_settings_default_on_and_load_from_old_files`. Fail, add fields with serde defaults, pass. Commit "Console settings".

### Task 5: Sounds and vibration

**Files:** Create `src/features/console/sounds.ts` (+ `sounds.test.ts`), `src/features/console/feedback.ts`.

**Interfaces:** `type Sound = 'open' | 'close' | 'move' | 'edge' | 'tab' | 'select' | 'back' | 'menuOpen' | 'menuClose' | 'play' | 'stop' | 'switch' | 'toggle' | 'error'`; `SOUNDS: Record<Sound, Note[]>` (`Note = {freq, at, length, type, gain, slideTo?}`); `gainFor(volume: number): number` (0→0, 100→0.5, curved); `playSound(sound, {enabled, volume})`; `rumble(pad, kind)`.

- [ ] Tests: every sound has notes and a distinct note pattern; `gainFor` 0 → 0, monotonic, ≤ 0.5; disabled plays nothing (no AudioContext created).
- [ ] Commit "Console sound effects".

### Task 6: Down into the whole library

**Files:** `navigation.ts` (+ tests), `ConsoleMode.tsx`, `console.css`.

**Interfaces:** `rowGames(list: GameView[], n = 10)` (most recently used of the tab); `gridGames(list)` (A–Z, by title, case-insensitive); `gridMove(i: number, a: 'left'|'right'|'up'|'down', cols: number, length: number): number | 'out'`.

- [ ] Tests: row max 10 newest; grid A–Z; gridMove clamps at sides, `up` from first row → `'out'`, `down` from last row stays, partial last row goes to its last tile.
- [ ] Home: zone `row | grid`; down from row → grid index 0; the page scrolls so the focused grid row is in view; background and title follow the focused game; sounds on move/edge.
- [ ] Commit "Console: the whole library below the row".

### Task 7: Console menu, settings, About, and saves from Home

**Files:** `ConsoleMode.tsx` (Menu: Resume, Settings, Exit console mode; `ConsoleSettings` screen), `console.css`.

- [ ] Settings rows: Sound effects, Volume (left/right in steps of 10), Controller vibration, Show clock, Start in console mode; About: version, Check for updates (shows result inline; if an update exists, "Version X is ready" and Install uses the existing update flow).
- [ ] Y on Home: open the game with its first non-active save focused; hint "Saves" when the game has more than one save.
- [ ] Every action plays its sound; select/play/stop/switch rumble if on.
- [ ] Commit "Console settings and About".

### Task 8: Smooth entrance and exit

**Files:** `ConsoleMode.tsx`, `src/app/App.tsx`, `console.css`, `shell.css`.

**Interfaces:** `phase: 'off' | 'covering' | 'opening' | 'on' | 'closing' | 'uncovering'`.

- [ ] Sequence: desktop scales to .97 and dims + curtain fades in (180 ms) → full screen → wait for the resize (max 400 ms) → logo pops (200 ms) → console fades in, tiles slide in staggered → 'on'. Closing reverses. Reduced motion: one fade, no scale. Exit pressed mid-entrance jumps to closing.
- [ ] Commit "Console mode opens and closes smoothly".

### Task 9: Installer refreshes Windows' icons

**Files:** `installer/src/setup.rs`.

- [ ] After install, run `ie4uinit.exe -show` hidden (Windows only), ignore failure. Windows `cargo check` for the installer. Commit "Refresh Windows' icons after installing".

### Finish

- [ ] `cargo test --workspace`, `npx tsc -b`, `npx vitest run`, `npm run build`, Windows `cargo check`; check no case-only name clashes; Playwright tour; self-review; push.
