# Checkpoint — Design System

## Design direction

Checkpoint is a modern, polished Windows desktop application for managing game-save backups and restores.

The visual identity comes from **black and orange**, artwork, and one pixel wordmark. Everything else is contemporary: one clean typeface, generous spacing, few lines, short motion, and a clear order of what matters.

The game's art is the decoration. The interface around it stays quiet.

## Color palette

| Token | Hex | Purpose |
|---|---|---|
| Background | `#090909` | Main application background |
| Sidebar | `#0D0D0D` | Navigation background |
| Surface | `#151515` | Cards, panels, content surfaces |
| Elevated | `#1C1C1C` | Menus, dialogs, raised controls |
| Hover | `#242424` | Hovered neutral surfaces |
| Border | `#292929` | Subtle dividers and outlines |
| Border strong | `#383838` | Emphasized boundaries |
| Orange | `#FF6A00` | Primary accent and key actions |
| Orange hover | `#FF8126` | Hover state |
| Orange pressed | `#E65F00` | Pressed state |
| Orange subtle | `#291507` | Selected backgrounds and subtle highlights |
| Text primary | `#F5F5F5` | Main text |
| Text secondary | `#B3B3B3` | Supporting text |
| Text muted | `#8A8A8A` | Metadata and disabled text |
| Success | `#62B77A` | Successful backup/restore |
| Warning | `#E6A23C` | Warnings |
| Danger | `#E15D55` | Errors and destructive actions |
| Info | `#76A9D5` | Informational states |

Controls, hovered rows and floating panels use white laid over what is behind them (`--fill` 8%, `--fill-hover` 13%, `--row-hover` 4%, `--line` 9%), so they look right on a surface and on artwork.

Use neutral black/charcoal surfaces. Do not introduce brown, bronze, beige, warm-grey, or additional accent palettes. Orange should be intentional, not applied to every component.

## Typography

- **Figtree** for everything: navigation, headings, buttons, paths, numbers. Tabular figures where numbers line up or change.
- **Press Start 2P** only for the CHECKPOINT wordmark.
- Six sizes: 12, 13, 14, 16, 20 and 28 px. Three weights: 400 for text, 500 for controls and names, 600 for headings and the primary button.
- Labels and headings are in sentence case. No capitals, no small label above a heading, no letter-spacing on text.

## Layout and components

- Build a modern desktop application, not a website dashboard template.
- Space separates things first, then a thin line, and only then a surface. A card inside a card is one too many.
- Corner radii: 6 px for controls, 8 px for panels and covers, 12 px for dialogs.
- No glow, no gradients on controls, no coloured shadows.
- **Buttons** are 36 px tall (30 px in rows) and as wide as their label; they never stretch across a row. One orange button per view, for what the page is for: Play on a game's page. The rest are neutral (a fill) or plain (no fill until hovered).
- **Less used actions** go in a ⋯ menu at the end of the row. Buttons don't appear on hover: what can be done is visible all the time.
- **Tabs** (Settings, choices in a dialog) are one track with a lighter marker that slides to the selected one.
- **Settings** are in four tabs: General, Backups, Library, Console and overlay. Each section has its name and one sentence on the left and its controls on the right, stacked at the smallest window.
- **Blur** is for what floats: the notification panel, menus, dropdowns and toasts. A dialog darkens the window behind it and doesn't blur it. Keep blurred panels neutral black; never tint them orange.
- The window row (console mode, bell and window buttons) has no background. A game's banner runs under it.
- Orange marks what is active or needs a decision: the primary button, the selected section's icon, Playing now, keyboard focus. It isn't used for decoration.
- Keep status indicators compact and readable: a dot and a few words.
- Icons go with a word, or stand alone only where everyone knows them (close, edit, delete, more).
- A page's content fades out under the window row as it scrolls, and lists fade out behind a floating bar. Nothing is cut mid-line.
- Every page works at the smallest window (1024×680), and the overlay on a 1280×720 screen.

## Signature game library

- The Library shows every game as a grid of covers: artwork is the main visual element, with the title and a concise backup status underneath.
- Clicking a cover opens the game's own page (saves, launcher, save locations, actions).
- Provide keyboard support (arrow keys, Enter, Esc to go back) and clear hover and focus states.
- Sections live in the sidebar; launchers are tags above the Library grid. Items that need attention (backup, restore, a question) go under the notification bell, not on the page.
- Keep the grid integrated into the modern app layout; do not style it like a retro arcade cabinet.

## Motion and interaction

- Use subtle transitions and micro-interactions, generally 120–220ms.
- Animate hover, focus, selection, dialog entry, and navigation changes with restraint.
- Use small fades/slides where they improve spatial understanding.
- Provide visible keyboard focus and respect reduced-motion preferences.
- Toggles: the thumb stretches when pressed and squashes as it travels. It never leaves the track.
- Long actions (backing up, restoring): the button becomes its own progress bar, fills, folds into a circle and draws a check (a cross if it failed), then turns back into the button. The morph is 220ms; the check draws after it.
- The app opens with its logo (about 2.5s, the one motion longer than the game page): the white pole draws up from its base, the orange flag is hoisted up it and waves in stepped frames at 2 frames a second, like an old game, then the view flies into the flag until it fills the window and the Library shows through it. A click or key skips to the end. Not shown with reduced motion.
- Covers fade in and rise a little the first time the Library shows; the ones further down are there when you scroll to them. Typing in the search never animates the grid.
- Opening a game is a container transform: the page opens out of the card it was clicked on, the cover rides along to its spot on the page, and going back folds the page into the cover and back into its grid spot (420ms, the one longer motion, because it covers the whole window).
- Pages slide in the direction of the sidebar: going down the list moves content up, going up moves it down.
- Counts and sizes (backups, selected games) count up to their new value in 500ms; they never animate on first load.
- Library covers tilt a few degrees toward the pointer with a soft highlight. Mouse only; off with reduced motion.
- Toasts show a thin bar counting down to dismissal. Hovering pauses it; swiping right dismisses.
- A status dot sends out one ring in its new colour when the status changes.
- Lists that are still loading show shimmering placeholder rows shaped like the real ones.
- Removing a game is press and hold (900ms): the button fills from left to right while held and drains if let go early. When full, the button morphs into the small window that offers Remove or Remove permanently (220ms). Enter or Space held does the same.
- The setup window (520×360) uses the same parts: the Install button becomes its own progress bar and draws a check, then the window shows Checkpoint is installed.
- An update waiting to install shows a small orange dot that sends out a soft ring every 4 seconds, beside its version number. No ring with reduced motion.
- Menus and popovers (notifications, dropdowns, suggestions) scale and fade out of the control that opened them, never from their own centre.
- The notifications panel stages focus: the app behind it dims and softens, the bell stays lit, and its items arrive in a short stagger.
- The flag in the sidebar, console mode, the overlay and the opening animation always waves in the wind at 5 frames a second, with a gust that pushes its fly end further. It stays still with reduced motion.
- No bouncing, scanlines, CRT effects, pixel transitions, or theatrical animation.
- Moving a list by keyboard or controller follows the press at once. Holding a direction repeats, then speeds up.

## Console mode and the overlay

**Size.** Both are drawn for 1920×1080 and scale with the screen: 1 rem is 20 px at 1080p, more on a 4K TV, less on a laptop. Use rem there, never px. Dialogs and toasts opened over them follow the same scale and use their buttons.

**Shared parts.** `.console-btn`, `.console-tile`, `.console-hints` and `.console-meta` are the same in both. Focus is an orange ring with a thin dark gap around the button or cover, with no glow. The hints at the bottom show the buttons of the controller in use, or the keys, and can be clicked.

**Home.** Tabs (Recent, Favorites, Installed, Stats), the selected game's banner with its logo and name at the bottom left, a row of the latest games, and every game A to Z below it.

**Screens.** A game, a save's backups, search with an on-screen keyboard, notifications and settings each fill the screen and slide over Home. B always goes back one step and returns to the button you came from.

**Sheets.** Choices and questions open on the right: one list, buttons top to bottom, the safe one focused when something is deleted.

- While a game starts, its banner fills the screen with its name until the game is in front. While it runs, Y on Home resumes it.
- The menu holds Search, Notifications, Settings, Power and Exit console mode. Power can put the PC to sleep, restart it or shut it down, and asks first for the last two.
- After 5 minutes without a press the screen goes dark and shows the time, which moves a little every minute so nothing burns in. Any button brings it back and does nothing else.
- Every sound is short and quiet, and each means one thing: move, edge, choose, back, open, close, tab, switch, start, stop, error. Holding a direction against an edge sounds once.
- The pointer hides the moment a controller is used, and stops reacting until the mouse moves again.
- When a controller drops out, a message says so, and the keyboard keeps working.
- A backup of another save says whose save it goes into before it is restored.
- The overlay opens over any game (borderless or windowed) with Shift+F1 or by holding View + Menu on a controller. It shows the game being played, how long, its save and latest backups, with Resume, Back up now, Screenshot, Stop and Game page (in Checkpoint). With nothing running it offers the last game and Back up changed games. A row of recent games starts another one.
- The overlay takes the controller and keyboard from the game while it's open, and shows the game's screen as it was the moment it opened behind its panels, so a game in exclusive full screen that steps aside never shows the desktop. Closing it brings the game back to the front, but only once every button and key is let go, so the press that closes it never reaches the game.
- Its Screenshot button saves the screen as it was the moment the overlay opened, so the overlay is never in the picture; a short white flash confirms it. Screenshots go to `Pictures\Checkpoint`, one folder per game.
- Closing the window quits Checkpoint unless Keep running in the tray is on.
- Right-click opens nothing except in text fields, on selected text that can be copied, and on covers and banners.

## Stats and favorites

- Playtime is counted from the moment a game's program runs until it closes. Stats shows this week, all time, sessions, a 7-day bar chart (today in orange) and the most played games.
- Favorites are pinned with the star on a game's page (Y in console mode). They show first in every list, carry a small orange star on their cover, and have their own sidebar entry and console tab, not a filter in the Library's top row.

## Backup and restore UX

- Make backup status immediately understandable.
- Clearly distinguish create backup, import archive, and restore actions.
- Preview restore destination and file conflicts before applying changes.
- Back up what a restore or a switch replaces, without asking. If it can't finish, put everything back and say so.
- Say which save a backup goes into when it isn't from the one being played.
- Use explicit confirmation for destructive or irreversible actions.
- Show progress, completion, and errors in clear modern UI patterns.

## Non-negotiable rules

1. The palette is black and orange. No brown or warm-grey color direction.
2. Retro applies to the wordmark and the waving flag only.
3. Keep all functional UI modern, clean, readable, and polished.
4. One typeface, Figtree, for all interface text.
5. Use orange as a focused accent, not as a flood of orange surfaces.
6. Avoid generic dashboard styling, excessive cards and heavy gradients. Use blur only where listed under Layout and components.
7. Prioritize clarity and trust in every backup and restore flow.

## What's new

- After an update, Checkpoint shows What's new once: the version, a one-line brief and the changes grouped as New, Improved and Fixed, each with a bold name. It comes from `CHANGELOG.md`, bundled at build time.
- About this update, in Settings › General › Updates and in console mode's settings, opens it again. In console mode the changes take focus one by one, so the controller scrolls through them.
