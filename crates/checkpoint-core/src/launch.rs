//! How to start a game: a launcher link for Steam, Epic and Ubisoft games, otherwise
//! the game's program from its install folder.

use std::path::{Path, PathBuf};

use crate::detect::Store;
use crate::switch::is_inside;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Launch {
    /// Open this link; the launcher starts the game.
    Url(String),
    /// Start this program (its folder as the working folder).
    Program(PathBuf),
    /// Several likely programs: the user picks one.
    Pick(Vec<PathBuf>),
    /// Checkpoint can't start this game.
    None,
}

/// Programs in a game's folder that are never the game itself.
const NOT_THE_GAME: &[&str] =
    &["setup", "crash", "redist", "dxsetup", "ue4prereq", "launcherhelper", "easyanticheat", "uninstall", "dotnet", "vcredist"];

fn is_game_program(path: &Path) -> bool {
    let name = path.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    name.ends_with(".exe") && !name.starts_with("unins") && !NOT_THE_GAME.iter().any(|w| name.contains(w))
}

/// Likely game programs in `install_dir`, at most two folders deep, sorted. When
/// exactly one is directly in the folder, it is the only one returned.
pub fn program_candidates(install_dir: &Path) -> Vec<PathBuf> {
    fn walk(dir: &Path, depth: usize, out: &mut Vec<(usize, PathBuf)>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                if depth < 2 {
                    walk(&p, depth + 1, out);
                }
            } else if is_game_program(&p) {
                out.push((depth, p));
            }
        }
    }
    if install_dir.as_os_str().is_empty() {
        return vec![];
    }
    let mut found = Vec::new();
    walk(install_dir, 0, &mut found);
    let top: Vec<&PathBuf> = found.iter().filter(|(d, _)| *d == 0).map(|(_, p)| p).collect();
    if let [only] = top.as_slice() {
        return vec![(*only).clone()];
    }
    let mut all: Vec<PathBuf> = found.into_iter().map(|(_, p)| p).collect();
    all.sort_by_key(|p| p.to_string_lossy().to_lowercase());
    all
}

/// How Play would start a game, without looking in its folder: "url", "program",
/// or `None` when it can't.
pub fn launch_kind(store: Store, store_id: Option<&str>, install_dir: &Path) -> Option<&'static str> {
    let id = store_id.is_some_and(|s| !s.is_empty());
    match store {
        Store::Xbox | Store::SavesOnly => None,
        Store::Steam | Store::Epic | Store::Ubisoft if id => Some("url"),
        _ if install_dir.as_os_str().is_empty() => None,
        _ => Some("program"),
    }
}

/// How to start a game. `chosen`: the program the user picked earlier, used when it
/// still exists inside `install_dir`.
pub fn launch_target(store: Store, store_id: Option<&str>, install_dir: &Path, chosen: Option<&Path>) -> Launch {
    let id = store_id.filter(|s| !s.is_empty());
    match (store, id) {
        (Store::Steam, Some(id)) => return Launch::Url(format!("steam://rungameid/{id}")),
        (Store::Epic, Some(id)) => return Launch::Url(format!("com.epicgames.launcher://apps/{id}?action=launch&silent=true")),
        (Store::Ubisoft, Some(id)) => return Launch::Url(format!("uplay://launch/{id}/0")),
        (Store::Xbox | Store::SavesOnly, _) => return Launch::None,
        _ => {}
    }
    if install_dir.as_os_str().is_empty() {
        return Launch::None;
    }
    if let Some(p) = chosen.filter(|p| p.is_file() && is_inside(p, install_dir)) {
        return Launch::Program(p.to_path_buf());
    }
    let mut found = program_candidates(install_dir);
    match found.len() {
        0 => Launch::None,
        1 => Launch::Program(found.remove(0)),
        _ => Launch::Pick(found),
    }
}

#[cfg(test)]
#[path = "launch_tests.rs"]
mod tests;
