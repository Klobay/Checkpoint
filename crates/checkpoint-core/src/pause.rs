//! Which programs to freeze while Checkpoint's overlay or console mode is in front.
//!
//! Windows hands controller input to every program, whichever window is in front, so a
//! running game keeps reacting to the buttons pressed in Checkpoint. Freezing it is the
//! only way to stop that without a driver.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::switch::is_inside;

/// How long a game's window must have been in front, all together, before it counts as
/// started. A game frozen while it starts would never open its window.
pub const STARTED_MS: u64 = 3000;

/// Programs that fill the screen without being a game (lower case).
const NOT_GAMES: [&str; 14] = [
    "chrome.exe", "msedge.exe", "firefox.exe", "brave.exe", "opera.exe", "vivaldi.exe", "vlc.exe", "mpc-hc64.exe", "mpv.exe",
    "obs64.exe", "discord.exe", "steamwebhelper.exe", "steam.exe", "powerpnt.exe",
];

/// A visible window of a program.
#[derive(Debug, Clone, PartialEq)]
pub struct Window {
    pub pid: u32,
    pub program: PathBuf,
    /// The window in front (for the overlay: the one it opened over).
    pub in_front: bool,
    /// How long it has been in front, all together.
    pub front_ms: u64,
    pub covers_screen: bool,
}

/// The process ids to freeze. `games`: the key and install folder of each game.
/// `choices` holds games whose own choice differs from `default`.
pub fn to_pause(windows: &[Window], games: &[(String, PathBuf)], default: bool, choices: &BTreeMap<String, bool>) -> Vec<u32> {
    let mut out: Vec<u32> = Vec::new();
    for w in windows {
        let game = games.iter().find(|(_, dir)| !dir.as_os_str().is_empty() && is_inside(&w.program, dir));
        let pause = match game {
            Some((key, _)) => choices.get(key).copied().unwrap_or(default) && (w.in_front || w.front_ms >= STARTED_MS),
            None => default && w.in_front && w.covers_screen && !never_a_game(&w.program),
        };
        if pause && !out.contains(&w.pid) {
            out.push(w.pid);
        }
    }
    out
}

fn never_a_game(program: &Path) -> bool {
    let path = program.to_string_lossy().replace('\\', "/").to_lowercase();
    let name = path.rsplit('/').next().unwrap_or_default();
    path.get(1..).is_some_and(|p| p.starts_with(":/windows/")) || NOT_GAMES.contains(&name)
}

#[cfg(test)]
#[path = "pause_tests.rs"]
mod tests;
