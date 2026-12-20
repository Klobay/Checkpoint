# Console polish, game logos and a cleaner game page — design

## Why

Console mode works, but it jumps into full screen, is silent, only moves left and right, and
has no settings. Banners on Steam are the game's wide art without its name, so they read as a
zoomed-in cover. The game page shows five buttons where one or two are used. The new logo
doesn't show on a taskbar icon pinned before the update.

## What the user asked for, as agreed

1. **Taskbar logo.** Windows keeps old icons for pinned programs. After installing, the
   installer tells Windows to refresh its icons.
2. **Opening and closing console mode** is one smooth sequence: the desktop shrinks and fades,
   a black curtain covers the window while it goes full screen (so the jump is never seen), the
   console fades in with the logo for a moment, and the first cover slides into focus. Closing
   runs it backwards. About 0.6 s; one plain fade with reduced motion.
3. **Sound effects** in console mode, made in the app (Web Audio), original, no sound files.
   Distinct sounds for: opening, closing, moving, reaching the end, changing tabs, opening a
   game, going back, the menu opening and closing, Play, Stop, switching saves, a setting
   changing, and an error.
4. **Console settings**, from the Menu. Only in console mode: sound effects on/off, volume,
   controller vibration on/off, show clock. Also there: start in console mode. An About section
   with the version and Check for updates.
5. **Moving down.** The top row is the 10 most recently used games of the current tab. Down
   scrolls into a grid of every game in that tab, A–Z; up from the grid's first row goes back.
6. **Switching saves in console mode** already works from a game's screen; make it easier to
   find: Y on Home opens the game with its saves focused.
7. **Game logos (choice a).** Wide art with the game's logo on it, like Steam's library page;
   the game's name stays in the bottom-left corner. Logo sources, first hit wins: Steam's local
   library cache (`<appid>_logo.png` or `<appid>/logo*.png`), Steam's CDN (`logo_2x.png`,
   `logo.png`), GOG's catalog `logo`. No logo: only the name shows.
8. **Game page "⋯" menu.** Back up now, Restore… and Add folder move into a three-dots menu at
   the right of the actions, with Change program.

## Calls I made (correct me)

- When a game has no Play button (saves only), Back up now stays a visible button: otherwise
  the page has no action at all. It is also in the menu.
- "Restore latest backup" (no saves on this PC) and "Add save folder" (no saves found) stay
  visible, since they are the only way forward for that game.
- Remove stays its own hold-to-remove button: holding is what keeps it from being pressed by
  mistake, and a menu item would lose that.
- Vibration uses the controller's rumble where Windows offers it; nothing happens otherwise.

## Approaches considered

- Sounds: audio files vs. synthesised. Synthesised: original, tiny, tunable, no licensing.
- Full-screen jump: animate the window size vs. hide it behind a curtain. Windows can't animate
  a window into full screen smoothly; the curtain hides it.
- Grid: a second screen vs. the same Home scrolling down. Same screen, like a console's home.
