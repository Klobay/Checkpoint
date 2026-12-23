<p align="center">
  <img src="docs/images/banner.svg" alt="Checkpoint" width="100%">
</p>

<h3 align="center">The game launcher for Windows that looks after your saves.</h3>

<p align="center">
  All your games in one library. Every save backed up, several saves per game,<br>
  and a console mode for the sofa.
</p>

<p align="center">
  <a href="https://github.com/Klobay/Checkpoint/releases/latest"><img src="https://img.shields.io/github/v/release/Klobay/Checkpoint?style=for-the-badge&label=Download&labelColor=0d0d0d&color=ff6a00" alt="Download the latest version"></a>
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-292929?style=for-the-badge&labelColor=0d0d0d" alt="Windows 10 and 11">
</p>

<p align="center">
  <a href="#get-it">Get it</a> ·
  <a href="#your-saves">Your saves</a> ·
  <a href="#the-launcher">The launcher</a> ·
  <a href="docs/GUIDE.md">Guide</a> ·
  <a href="CHANGELOG.md">What's new</a>
</p>

## Get it

1. Download `Checkpoint_…_x64-setup.exe` from the [latest release](https://github.com/Klobay/Checkpoint/releases/latest).
2. Run it. Checkpoint finds your games and their saves by itself.
3. Press **Play**.

Prefer no installation? The release also has a portable `.exe`.

## Your saves

This is the part Checkpoint is built around.

<img src="docs/images/game.webp" alt="A game's page with its two saves, Endgame and Mid-game, and a Switch button" width="100%">

**Several saves per game.** Keep "Endgame" and "Mid-game", or one save per person on the PC. **Switch** stores your current progress first, then puts the other save's files back exactly as they were. Changed your mind? **Undo**.

| | |
| :-- | :-- |
| **Backed up by itself** | When a game closes, every 15 minutes while you play, and every few hours. |
| **Safe from the wrong cloud save** | If a cloud puts another save back, Checkpoint notices, asks, and overwrites nothing while it waits. |
| **A second copy elsewhere** | Pick another drive and every backup is copied there too. If it's unplugged, the copies catch up later. |
| **Restores you can undo** | Every file is checked first, what it replaces is backed up, and if anything goes wrong your files are put back. |
| **Checks itself** | **Check backups** reads every backup back, and mends a damaged one from the second copy. |
| **Moves to a new PC** | Take one game or all of them in a single `.checkpoint` file, with settings, playtime and favorites. |
| **Knows where saves are** | Save locations for about 21,000 games, from the [Ludusavi manifest](https://github.com/mtkennerly/ludusavi-manifest). |

## The launcher

<img src="docs/images/library.webp" alt="The library with game covers, filters for each launcher and a sort menu" width="100%">

**One library** for Steam, Epic Games, GOG, Ubisoft Connect, EA, Xbox and the games you add yourself, with covers, banners and logos found for you.

### Console mode

Press `F11` or the gamepad button, lean back and use a controller. Play, switch saves, restore a backup, search with an on-screen keyboard, or put the PC to sleep, all from the sofa. It works with Xbox and PlayStation controllers, a keyboard or a mouse, and fits any screen up to 4K.

<table>
  <tr>
    <td width="50%"><img src="docs/images/console.webp" alt="Console mode's home screen with a row of recent games"></td>
    <td width="50%"><img src="docs/images/console-saves.webp" alt="A game in console mode with Play and its saves"></td>
  </tr>
</table>

### Overlay and stats

<table>
  <tr>
    <td width="50%"><img src="docs/images/overlay.webp" alt="The overlay with Play, Back up changed games, Screenshot and recent activity"></td>
    <td width="50%"><img src="docs/images/stats.webp" alt="Stats with playtime for the week and the most played games"></td>
  </tr>
  <tr>
    <td valign="top"><strong>Over any game.</strong> Press <code>Shift+F1</code>, or hold View + Menu (Create + Options on PlayStation), to back up, take a screenshot or jump into another game. The game pauses behind it.</td>
    <td valign="top"><strong>Your playtime.</strong> This week, all time, the last 7 days and your most played games.</td>
  </tr>
</table>

<sub>Pictures show sample games with drawn covers. Your library shows the real art.</sub>

## Good to know

- **Pausing has limits.** Games that run as administrator, and some with anti-cheat, can't be paused. Online games may lose their connection, so you can turn pausing off for each game.
- **Xbox app games** can be backed up and restored, but not switched between saves.
- **Your backups are yours.** They're in `Documents\Checkpoint\Vault`, and uninstalling Checkpoint never deletes them.
- **Little leaves your PC.** To find artwork, only a game's name or store ID is sent. You can turn that off.
- **Something missing?** Checkpoint hasn't been tried on many different PCs yet. If it misses a game or finds a save in the wrong place, please [open an issue](https://github.com/Klobay/Checkpoint/issues).

## More

| | |
| :-- | :-- |
| [Guide](docs/GUIDE.md) | Every feature in detail, keyboard shortcuts, where files are kept, the `.checkpoint` format |
| [What's new](CHANGELOG.md) | Changes in each version |
| [Building](docs/BUILDING.md) | Build, test and work on Checkpoint |
| [Releasing](docs/RELEASING.md) | Publish a new version |
| [Credits](THIRD_PARTY.md) | Third-party software and data |

<p align="center">
  <img src="src/assets/logo.svg" alt="" width="56"><br>
  <sub>Made with Tauri, Rust and React.</sub>
</p>
