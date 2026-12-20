# Checkpoint as a launcher — design

Agreed with the user on 2026-12-20. Five parts, built in this order.

## 1. Save protection against game clouds (all games)

**Why.** Forza Horizon 5 (Steam) also keeps saves in the player's Xbox cloud. After a correct
switch back to "Main", the game downloaded the other save's progress over the folder; when it
closed, Checkpoint stored that into Main. Any game or launcher with its own cloud can do this.
Checkpoint can't control those clouds, so it must never store the wrong progress into a save,
and must say clearly when a cloud replaced a switched save.

**Design.**
- `autosave::claimed_by(vault, key, live) -> Result<Option<String>>`: compares the live files by
  content (sha256) with the newest backup of every save. Returns another save's id when more
  files equal that save's newest backup than the newest backup of the save being played (and at
  least one does). Exact match of the whole folder with another save counts too.
- **Watch at the start of play.** When a session starts, and on each poll for the first 3
  minutes, if the folder's fingerprint changed since the last check, run `claimed_by`. If another
  save claims it: emit `cloud-replaced {title, played, other}` once per session, log an Activity
  error, remember on the game that its cloud replaces switched saves (`GameSlots.cloud_replaced`),
  and mark the session.
- **Check before storing.** Every backup into the save being played goes through
  `backup_if_new` (session end, schedule, Back up now, Play). If `claimed_by` names another save,
  it stores nothing and sets the game to "Which save is this?" (`review`), answered with the
  existing banner. Nothing is overwritten.
- **Warn before switching** a game that has its own cloud: `GameView.own_cloud` is true for
  Ubisoft and EA games and for games remembered with `cloud_replaced`. The switch confirmation
  says: "<Game> also keeps saves in its own cloud, which can put back the save you are leaving.
  Turn off cloud saves in the game first, or check the save after it starts."

## 2. Quick ones

- **Stop.** While a game runs, Play becomes **Stop** (secondary button, square icon). It asks
  "Stop <Game>? Progress the game hasn't saved yet is lost." and then ends every program running
  from the game's install folder (`Platform::stop_programs(dir) -> usize`, sysinfo kill on
  Windows). The session then ends as usual and progress is stored.
- **Installed filter.** The Library's launcher row gets **Installed** after **All games**.
- **Banners.** Each game gets a wide banner (Steam `library_hero`, local Steam library cache
  first; GOG catalog `backgroundImage` by name), served by a new `banner` image protocol with the
  same cache, miss-marker and custom-image rules as covers. The game page shows the banner behind
  its header, faded into black. Console mode uses it full screen.
- **Right-click to change images.** Right-click a cover (Library card, game page) or the game
  page banner: a small menu with **Choose an image…** and, when a custom one is set, **Use the
  one found online**. The "Change cover…" section is removed.

## 3. New logo

The pixel flag (white pole with grey shading, orange flag with darker orange shading and a
notched fly end, dark base) drawn as crisp pixel rects on a 16-unit grid, used for the sidebar
mark, the app/window icons (`npx tauri icon`), the installer and the opening animation (its
waving frames redrawn on the same grid). Layout and the rest of the design stay as they are.

## 4. Console mode

Full-screen, controller-first, in the style of Xbox / PlayStation / Steam Big Picture.
- **Open:** a gamepad button next to the notification bell in the top bar, or `F11`. Settings:
  **Start in console mode**. **Leave:** menu button → **Exit console mode**, or `Esc` on the home
  screen. The window goes full screen on enter and back on leave.
- **Home:** the selected game's banner fills the screen and cross-fades on move. Top bar: logo,
  tabs **Recent / Installed / All** (LB/RB), clock, controller icon when one is connected. A row
  of large covers; the selected one is bigger with an orange ring; under it the title, the save
  being played and when it was last backed up. Hint bar at the bottom with Xbox or PlayStation
  glyphs matching the controller (keyboard glyphs otherwise).
- **Game screen (A):** big banner, title, **Play / Stop**, the saves list (A on a save switches to
  it, with the same checks and warnings), B goes back.
- **Input:** Gamepad API polled each frame (stick and D-pad with repeat, A/B/X/Y, LB/RB, Start),
  keyboard (arrows, Enter, Esc/Backspace, Q/E for tabs), mouse.
- Motion 120–220 ms per DESIGN.md (cover scale, banner fade); off with reduced motion.
- Recent: games by last session end or save change, newest first.

## 5. README

Present Checkpoint as a game launcher for Windows whose special part is the save system: every
game's saves backed up, several saves per game switched with one click, progress stored when the
game closes, protected from clouds that put back the wrong save. Keep the rest (formats, where
things are kept, building) accurate.

## Not changing

Backup format, vault layout, existing screens beyond what is listed.
