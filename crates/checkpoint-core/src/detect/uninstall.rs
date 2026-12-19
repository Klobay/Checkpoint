//! Windows "installed apps" entries (EA app, Ubisoft Connect, Battle.net, standalone
//! installers). Only entries whose folder matches a known game are reported.

use std::path::PathBuf;

use super::{clean_title, has_program, InstalledGame, Store};
use crate::manifest::ManifestIndex;
use crate::platform::{Hive, Platform};

const KEYS: [(Hive, &str); 3] = [
    (Hive::LocalMachine, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
    (Hive::LocalMachine, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"),
    (Hive::CurrentUser, r"Software\Microsoft\Windows\CurrentVersion\Uninstall"),
];

fn store_from_publisher(publisher: &str) -> Store {
    let p = publisher.to_lowercase();
    if p.contains("electronic arts") || p.starts_with("ea ") {
        Store::Ea
    } else if p.contains("ubisoft") {
        Store::Ubisoft
    } else if p.contains("blizzard") || p.contains("activision") {
        Store::BattleNet
    } else {
        Store::Other
    }
}

pub fn detect(p: &dyn Platform, idx: &ManifestIndex) -> Vec<InstalledGame> {
    let mut out = Vec::new();
    for (hive, key) in KEYS {
        for sub in p.reg_subkeys(hive, key) {
            let k = format!(r"{key}\{sub}");
            let Some(loc) = p.reg_str(hive, &k, "InstallLocation").filter(|s| !s.trim().is_empty()) else { continue };
            let install_dir = PathBuf::from(loc.trim().trim_matches('"').trim_end_matches(['\\', '/']));
            let folder = install_dir.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
            let display = p.reg_str(hive, &k, "DisplayName").map(|d| clean_title(&d));
            let Some(game_key) = idx
                .by_install_dir(&folder)
                .first()
                .cloned()
                .or_else(|| display.as_deref().and_then(|d| idx.by_title(d)).map(str::to_string))
            else {
                continue;
            };
            if !has_program(&install_dir) {
                continue;
            }
            let title = display.filter(|d| !d.is_empty()).unwrap_or_else(|| game_key.clone());
            let store = store_from_publisher(&p.reg_str(hive, &k, "Publisher").unwrap_or_default());
            out.push(InstalledGame {
                key: game_key,
                title,
                store,
                store_id: None,
                root: install_dir.parent().map(PathBuf::from).unwrap_or_default(),
                install_dir,
                art: None,
            });
        }
    }
    out
}
