# Layout Redesign Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Move section navigation to a top bar, launchers to the left sidebar, show every game in a grid, give each game its own page, and move "needs backup / to restore / needs a look" into a notification bell.

**Architecture:** Frontend only. A top bar holds the wordmark, the four section tabs (Library, Vault, Import, Activity), the bell, Settings and the window buttons. The sidebar lists launchers with counts; picking one shows the Library filtered to it. Library is a cover grid; clicking a cover opens the game page (route `game`). Pure helpers in `src/lib/library.ts` decide launcher counts, filtering and notifications.

**Tech Stack:** React 19, TypeScript, motion/react, lucide-react, Vitest.

**Spec:** the user's request in conversation (2026-12-18): sections top left; launchers and added games on the left sidebar, "Added" renamed; Library shows all games, a click opens a separate game page (saves, launcher, …); needs backup and to restore become notifications under a bell at the top right; other design fixes welcome. DESIGN.md still applies (palette, Inter UI, Press Start 2P only for wordmark/markers, motion 120–220 ms).

## Global Constraints

- Palette, fonts and motion from DESIGN.md; no new accent colours.
- Window drag region stays on the top bar; caption buttons stay top right.
- Ctrl+1..4 still jump to Library, Vault, Import, Activity; Ctrl+5 Settings.
- "Added" is shown as "Added by you".

## Review Focus

- A launcher filter that leaves zero games (e.g. after a rescan) falls back to "All games".
- Opening a game that disappears after a scan returns to the Library instead of a blank page.
- The bell must work from every section and close on Escape and outside click.
- Keyboard: grid covers reachable with Tab and arrow keys; Enter opens; Escape/Backspace on the game page goes back.
- Narrow windows (≈1000 px): top bar tabs, bell and caption buttons don't overlap.

---

### Task 1: Library helpers

**Files:** Create `src/lib/library.ts`, `src/lib/library.test.ts`

**Interfaces — Produces:**
- `type Launcher = 'all' | Store`
- `LAUNCHERS: { value: Store; label: string }[]` (manual → "Added by you")
- `launcherCounts(games): { value: Launcher; label: string; count: number }[]` — "All games" first, then launchers with count > 0 in LAUNCHERS order.
- `filterGames(games, launcher, query): GameView[]` — case-insensitive title match.
- `notifications(games): { review: GameView[]; backup: GameView[]; restore: GameView[]; count: number }` — review = needsReview, backup = changed | neverBackedUp, restore = restorable.

- [ ] Write tests (counts order and labels, filtering, notification grouping and count), run → FAIL, implement, run → PASS, commit.

### Task 2: Shell — top bar, launcher sidebar, routes

**Files:** Modify `src/app/store.tsx`, `src/app/App.tsx`, `src/app/Sidebar.tsx`, `src/styles/shell.css`; Create `src/app/TopBar.tsx` (replaces `TitleBar.tsx`).

**Interfaces — Produces:** `Route` gains `'game'`; store gains `launcher`, `setLauncher(l)`, `openGame(key)`, `back()`.

- [ ] Top bar: logo + wordmark, tabs with animated underline, spacer (drag region), bell, Settings icon, caption buttons.
- [ ] Sidebar: "Games" marker, launcher list with counts (sets launcher and goes to Library), footer with vault status/progress.
- [ ] `npx tsc -b` clean; commit.

### Task 3: Notification bell

**Files:** Create `src/features/notifications/Bell.tsx`; styles in `shell.css`.

- [ ] Bell button with count badge; popover with sections "Needs a look", "Need a backup" (with "Back up all"), "Ready to restore"; each row opens the game page, with an inline action (Back up / Restore). Empty state. Closes on Escape and outside click. Commit.

### Task 4: Library grid and game page

**Files:** Rewrite `src/screens/Library/Library.tsx`; Create `src/screens/Game/GamePage.tsx` (from `GameDetail.tsx`); Delete `Carousel.tsx`, `GameDetail.tsx`; styles in `screens.css`.

- [ ] Library: header (title for current launcher, summary, search, Scan, Add game), vault alert, cover grid with status line, arrow-key navigation, empty states.
- [ ] Game page: back link, cover + title + launcher + status + actions, facts, locations, saves panel.
- [ ] Remove carousel CSS. `npx tsc -b`, `npx vitest run`, `npm run build`; screenshots of Library, game page, bell, other sections; commit.

### Task 5: Docs

- [ ] README "What it does" mentions the bell and game page; DESIGN.md "Signature game library" updated to the grid; commit and push.
