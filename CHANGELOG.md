# Changelog

Every release gets a section here, newest first. Checkpoint shows the section for the version you're running once after an update, and again from Settings > General > About this update. A section starts with `## ` and the version, then a short brief, then groups that start with `### ` (New, Improved, Fixed). Each change is one `- ` line; a bold name with a colon at its start becomes its title.

## 1.0.0

Your saves are harder to lose, console mode does everything a console's home does, and the whole app has a calmer, faster design.

### New

- **Search in console mode:** find a game with an on-screen keyboard, or type on a real one.
- **Backups in console mode:** open a save to see all its backups, restore one, undo that, or keep one forever.
- **Power menu:** put the PC to sleep, restart it or shut it down from console mode.
- **Notifications in console mode:** see which games need a backup or an answer, without leaving the sofa.
- **Saves from the sofa:** add, rename and delete a game's saves in console mode.
- **Starting screen:** console mode shows the game's art until the game is in front.
- **Jump by letter:** LT and RT skip through the full game list, and the right stick scrolls a page at a time.
- **Check backups:** Settings reads every backup back and tells you if one is damaged. If your second place has a good copy, it is mended from there.
- **Move the backups folder:** choose a new place in Settings and everything moves with it, each file checked.

### Improved

- **A new look:** one typeface, calmer surfaces, clearer buttons, and Settings in four tabs.
- **Overlay:** Resume comes first, so one press takes you back to your game.
- **Fits any screen:** console mode and the overlay scale with the screen, from a small laptop to a 4K TV.
- **Restoring:** the save becomes exactly what it was, without newer files mixed in. You can choose to keep those.
- **If a restore can't finish:** your files are put back as they were, and Checkpoint tells you.
- **Backups:** Restore is always in view, and the rest is in the ⋯ menu beside it.
- **Speed:** typing in the search, moving through a big library and opening a full backups folder are much quicker, and console mode uses almost nothing while it waits.
- **Controllers:** steadier stick movement, faster scrolling when you hold a direction, battery level on wireless Xbox controllers, and a message when a controller drops out.

### Fixed

- **Damaged files:** a new backup no longer relies on a stored file that was damaged on disk.
- **Interrupted switch:** a switch cut off by a crash or a power cut is finished the next time Checkpoint starts.
- **Half-written backups:** Checkpoint waits until the game is done writing its save.
- **Restore after a switch:** Restore on a game's page offers the newest backup of the save you're playing, not of the one you left.
- **Another save's backup:** Checkpoint warns you before it goes into the save you're playing.
- **Adding a save from a file:** a file that was already in your backups is no longer taken out of its own save.
- **Kept forever:** backups stay marked even if the list of backups has to be rebuilt.
- **Windows registry saves:** backups of games that keep their save only in the registry can be restored.
- **Selected tab:** the marker behind the selected tab shows again.
- **Failed update:** Try again in the setup window shows its progress.

## 0.9.0

Your saves are safer: backups while you play and a second copy on another drive. The game now stops behind the overlay and console mode, and Checkpoint has its own uninstaller.

### New

- **Back up while you play:** every 15 minutes, new progress is backed up while the game runs. Choose how often, or turn it off, in Settings. Only the newest 4 of these are kept for each save.
- **Second place for backups:** pick another drive or folder in Settings and every backup is copied there too. If the drive is unplugged, the copies catch up when it's back.
- **The game pauses behind Checkpoint:** while the overlay or console mode is open, the game stands still, so your controller no longer plays it. Turn it off in Settings, or for one game such as an online game.
- **PlayStation controllers:** hold Create + Options to open the overlay, without Steam running.
- **Start with Windows:** a switch in Settings. Checkpoint starts in the tray, out of your way.
- **Sort the library:** by name, recently played, most played or largest saves.
- **Uninstaller:** removing Checkpoint opens its own window. Your backups always stay, and it shows where they are.

### Improved

- **Settings backup:** playtime, favorites and your choices for each game are now included, and a copy is saved every day.
- **Updates:** a download is checked before it's installed, and installing waits for a running backup or restore.
- **Quitting:** Checkpoint finishes a backup, restore or switch before it closes.
- **Restoring:** a restore can't start while the game runs, so the game can't overwrite it.

### Fixed

- **Backups made mid-save:** a save the game was still writing is backed up again when it's done, instead of being kept half-written.
- **Save names and labels:** two things happening at once can no longer lose a name, a label or Keep forever.
- **Opening Checkpoint twice:** it brings up the window that's already open instead of starting a second copy.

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
