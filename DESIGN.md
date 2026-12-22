# Checkpoint — Design System

## Design direction

Checkpoint is a modern, polished Windows desktop application for managing game-save backups and restores.

The visual identity comes from **black + orange color**, with a **retro display font used selectively**. The interface itself must remain contemporary: clean typography, modern spacing, refined components, subtle motion, and clear information hierarchy.

**Important distinction:** retro typography, modern interface. Do not make the whole application look retro, pixelated, terminal-like, or like an old operating system.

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
| Text secondary | `#A3A3A3` | Supporting text |
| Text muted | `#707070` | Metadata and disabled text |
| Success | `#62B77A` | Successful backup/restore |
| Warning | `#E6A23C` | Warnings |
| Danger | `#E15D55` | Errors and destructive actions |
| Info | `#76A9D5` | Informational states |

Use neutral black/charcoal surfaces. Do not introduce brown, bronze, beige, warm-grey, or additional accent palettes. Orange should be intentional, not applied to every component.

## Typography

Use two distinct roles:

- **Retro display:** `Press Start 2P`. Only for the CHECKPOINT wordmark. Tags, labels and initials on missing covers use Inter: pixel type is hard to read at small sizes.
- **Modern interface:** `Inter` for navigation, body copy, buttons, forms, tables, dialogs, and all functional UI.
- `JetBrains Mono` only for file paths and raw error text. Dates, sizes and key names use Inter, with tabular figures where numbers line up.

The retro font is an accent, not the main UI font. Never use it for paragraphs, button labels, dense navigation, or small unreadable text.

## Layout and components

- Build a modern desktop application, not a website dashboard template.
- Keep a clear navigation/content hierarchy and purposeful negative space.
- Use cards only where they group related information; avoid card grids for everything.
- Use restrained corner radii: generally 8–12px.
- Use thin neutral borders and subtle elevation; avoid heavy shadows.
- Glass (translucent surface + background blur) is used for the sidebar and overlays: the notification panel, dialogs and toasts. The window row (bell and window buttons) has no background. A game's page shows its cover blurred behind the header. Keep glass neutral black; never tint it orange.
- Buttons should be modern, clear, and consistent. Primary actions use orange; secondary actions use dark neutral surfaces.
- Keep status indicators compact and readable.
- Use icons consistently and avoid decorative icon clutter.
- Labels are in sentence case, never all capitals.
- Buttons are as wide as their label; they don't stretch across a row.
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
- Opening a game is a container transform: the page opens out of the card it was clicked on, the cover rides along to its spot on the page, and going back folds the page into the cover and back into its grid spot (420ms, the one longer motion, because it covers the whole window).
- Pages slide in the direction of the sidebar: going down the list moves content up, going up moves it down.
- Counts and sizes (history size, backups, selected games) count up to their new value in 500ms; they never animate on first load.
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

## Console mode and the overlay

- Console mode's Home shows the chosen tab's games in the top row and every game, A to Z, below it.
- While a game runs, console mode offers Resume beside Stop on its page (and Y on Home), which brings the game's window back to the front.
- Closing the window quits Checkpoint unless Keep running in the tray is on.
- Console mode is console all the way down: its menu is one vertical list, and confirmations, program pickers and toasts take the console's look (large type, buttons stacked top to bottom, orange focus ring, no close crosses) while it's open.
- The pointer hides the moment a controller is used in console mode or the overlay, and stops reacting until the mouse moves again.
- The overlay opens over any game (borderless or windowed) with Shift+F1 or by holding View + Menu on a controller. It shows the game being played, the session time, its saves and latest backups, with Back up now, Stop game and Open in Checkpoint; with nothing running it offers the last game and Back up changed games. A row of recent games starts another one. It takes the controller and keyboard from the game while it's open, and shows the game's screen as it was the moment it opened behind its dimmed panels, so a game in exclusive full screen that steps aside never shows the desktop or the launcher. Closing it brings the game back to the front, but only once every controller button and key is let go, so the press that closes it never reaches the game. An option pauses the game while it's open.
- Right-click opens nothing except in text fields and on selected text that can be copied.
- The overlay's shortcut, controller buttons and on/off live in Settings, and the controller buttons and on/off also in console mode's settings. Its Screenshot button saves the screen as it was the moment the overlay opened, so the overlay itself is never in the picture; a short white flash confirms it. Screenshots go to `Pictures\Checkpoint`, one folder per game.

## Stats and favorites

- Playtime is counted from the moment a game's program runs until it closes. Stats shows this week, all time, sessions, a 7-day bar chart (today in orange) and the most played games.
- Favorites are pinned with the star on a game's page (Y in console mode). They show first in every list, carry a small orange star on their cover, and have their own sidebar entry and console tab, not a filter in the Library's top row.

## Backup and restore UX

- Make backup status immediately understandable.
- Clearly distinguish create backup, import archive, and restore actions.
- Preview restore destination and file conflicts before applying changes.
- Offer a safety backup before overwriting existing saves.
- Use explicit confirmation for destructive or irreversible actions.
- Show progress, completion, and errors in clear modern UI patterns.

## Non-negotiable rules

1. The palette is black and orange. No brown or warm-grey color direction.
2. Retro applies to the display font only — not the entire interface.
3. Keep all functional UI modern, clean, readable, and polished.
4. Use Inter for almost all interface text.
5. Use orange as a focused accent, not as a flood of orange surfaces.
6. Avoid generic dashboard styling, excessive cards and heavy gradients. Use glass only where listed under Layout and components.
7. Prioritize clarity and trust in every backup and restore flow.

## What's new

- After an update, Checkpoint shows What's new once: the version, a one-line brief and the changes grouped as New, Improved and Fixed, each with a bold name. It comes from `CHANGELOG.md`, bundled at build time.
- About this update, at the bottom of Settings › About and in console mode's settings, opens it again. In console mode the changes take focus one by one, so the controller scrolls through them.
