# Changelog

Every release gets a section here, newest first. Checkpoint shows the section for the version you're running once after an update, and again from Settings > About > About this update. A section starts with `## ` and the version, then a short brief, then groups that start with `### ` (New, Improved, Fixed). Each change is one `- ` line; a bold name with a colon at its start becomes its title.

## 0.8.0

Console mode becomes a full console, with an overlay you can open over your games, playtime stats, favorites and screenshots.

### New

- **Overlay:** open it over any game with Shift+F1 or by holding View + Menu. Back up, stop the game, take a screenshot or jump into another game without leaving it.
- **Screenshots:** take them from the overlay (X on a controller). They're saved in Pictures\Checkpoint, one folder per game, and show on the game's page.
- **Stats:** a new page in the sidebar and a tab in console mode with this week, all time, sessions, the last 7 days and your most played games.
- **Playtime:** Checkpoint keeps every play session and shows how long you've played each game.
- **Favorites:** pin a game with the star on its page (Y in console mode). Favorites come first everywhere and have their own sidebar entry and console tab.
- **Resume:** while a game runs, Resume beside Stop in console mode (or Y on Home) brings it back to the front.
- **Overlay settings:** choose its keyboard shortcut and controller buttons, turn it off, or pause the game while it's open.
- **What's new:** after each update Checkpoint shows what changed, and Settings > About keeps it.

### Improved

- **Console mode:** a full console, with a vertical menu and its own look for confirmations, program pickers and notifications. All games are listed below every tab.
- **Controller:** the mouse pointer hides as soon as you use a controller, and the overlay takes the controller so the game doesn't react behind it.
- **Look and feel:** a polish pass across the app, a bigger app icon, and the flag now waves in the wind everywhere it shows.
- **Right-click:** opens nothing except where it's useful, like text fields.
- **Easier to read:** tags, labels, dates, sizes and key names use the normal font. The pixel font is only for the Checkpoint name.
- **Tidier pages:** settings buttons are no longer stretched, empty gray boxes are gone, the bell stays visible under its number, and text fades out as you scroll instead of being cut.
- **Speed:** playtime, favorites, screenshots and activity load without holding up the app.

### Fixed

- **Overlay over fullscreen games:** it no longer shows the launcher behind it; the game comes back to the front when you close the overlay.
- **Buttons reaching the game:** the button that closes the overlay no longer reaches the game, and console mode no longer reacts while the overlay is open.
- **Overlay on smaller screens:** the title, buttons and lists fit on 1366x768 and 1280x720 screens, and Play is selected when it opens.
- **Make a backup file:** the backup button no longer runs off a small window, and games no longer show around it.
- **Screenshots:** they capture only the game's screen, never the other monitor or the overlay.
- **Tray:** closing the window quits Checkpoint unless Keep running in the tray is on.
- **Installed filter:** pressing Installed in the Library no longer jumps back to All games.
- **Settings:** two quick changes can no longer overwrite each other, and desktop and console mode stay in sync.
- **Play sessions:** a game still running when Checkpoint quits is still counted, and pressing Play twice quickly starts the game once.
- **Stats:** days are counted right across daylight saving changes.
- **Damaged data files:** they're kept aside instead of being lost.
