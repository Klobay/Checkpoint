//! Folder scan for non-standard installs: well-known game folders on every drive
//! plus user-chosen roots, matched by folder name against the save database.

use std::path::{Path, PathBuf};

use super::{InstalledGame, Store};
use crate::manifest::ManifestIndex;
use crate::platform::Platform;

const DRIVE_FOLDERS: [&str; 10] = [
    "Games",
    "SteamLibrary/steamapps/common",
    "GOG Games",
    "Epic Games",
    "XboxGames",
    "Program Files/Epic Games",
    "Program Files (x86)/GOG Galaxy/Games",
    "Program Files/EA Games",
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
            out.push(InstalledGame {
                key: key.clone(),
                title: key.clone(),
                store: if xbox { Store::Xbox } else { Store::Other },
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

pub fn detect(p: &dyn Platform, idx: &ManifestIndex, extra_roots: &[PathBuf]) -> Vec<InstalledGame> {
    let mut roots: Vec<PathBuf> = extra_roots.to_vec();
    for drive in p.fixed_drives() {
        for f in DRIVE_FOLDERS {
            let r = drive.join(f);
            if r.is_dir() {
                roots.push(r);
            }
        }
    }
    let mut out = Vec::new();
    for r in roots {
        scan_root(&r, idx, 2, &mut out);
    }
    out
}
