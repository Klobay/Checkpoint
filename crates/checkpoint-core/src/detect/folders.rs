//! Folder scan for non-standard installs: well-known game folders on every drive
//! plus user-chosen roots, matched by folder name against the save database.

use std::path::{Path, PathBuf};

use super::{has_program, store_for_path, InstalledGame, Store};
use crate::manifest::ManifestIndex;
use crate::platform::Platform;

const DRIVE_FOLDERS: [&str; 17] = [
    "Games",
    "EA Games",
    "Origin Games",
    "Ubisoft Games",
    "Program Files/EA Games",
    "Program Files (x86)/EA Games",
    "Program Files (x86)/Origin Games",
    "Program Files/Ubisoft/Ubisoft Game Launcher/games",
    "Program Files (x86)/Epic Games",
    "SteamLibrary/steamapps/common",
    "GOG Games",
    "Epic Games",
    "XboxGames",
    "Program Files/Epic Games",
    "Program Files (x86)/GOG Galaxy/Games",
    "Program Files (x86)/Ubisoft/Ubisoft Game Launcher/games",
    "Program Files (x86)/Steam/steamapps/common",
];

fn scan_root(root: &Path, idx: &ManifestIndex, depth: usize, out: &mut Vec<InstalledGame>) {
    let Ok(rd) = std::fs::read_dir(root) else { return };
    let xbox = root.file_name().is_some_and(|n| n.eq_ignore_ascii_case("XboxGames"));
    for entry in rd.filter_map(Result::ok) {
        if !entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if let Some(key) = idx.by_install_dir(&name).first() {
            if !has_program(&entry.path()) {
                continue; // only saves or settings left behind
            }
            out.push(InstalledGame {
                key: key.clone(),
                title: key.clone(),
                store: if xbox { Store::Xbox } else { store_for_path(&entry.path()) },
                store_id: None,
                install_dir: entry.path(),
                root: root.to_path_buf(),
                art: None,
            });
        } else if depth > 1 {
            // e.g. D:\Games\Publisher\Game
            scan_root(&entry.path(), idx, depth - 1, out);
        }
    }
}

/// Every folder the scan looks in: the user's own plus the well-known ones that exist.
pub fn roots(p: &dyn Platform, extra_roots: &[PathBuf]) -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = extra_roots.to_vec();
    for drive in p.fixed_drives() {
        for f in DRIVE_FOLDERS {
            let r = drive.join(f);
            if r.is_dir() {
                roots.push(r);
            }
        }
    }
    roots
}

pub fn detect(p: &dyn Platform, idx: &ManifestIndex, extra_roots: &[PathBuf]) -> Vec<InstalledGame> {
    let mut out = Vec::new();
    for r in roots(p, extra_roots) {
        scan_root(&r, idx, 2, &mut out);
    }
    out
}
