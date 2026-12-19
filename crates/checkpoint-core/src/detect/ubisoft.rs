//! Ubisoft Connect: `HKLM\SOFTWARE\WOW6432Node\Ubisoft\Launcher\Installs\<id>\InstallDir`.
//! `<root>` for Ubisoft games is the launcher folder, where `savegames` lives.

use std::path::PathBuf;

use super::{has_program, InstalledGame, Store};
use crate::manifest::ManifestIndex;
use crate::platform::{Hive, Platform};

const KEY: &str = r"SOFTWARE\WOW6432Node\Ubisoft\Launcher";

fn clean(p: &str) -> PathBuf {
    PathBuf::from(p.trim().trim_matches('"').trim_end_matches(['\\', '/']))
}

pub fn detect(p: &dyn Platform, idx: &ManifestIndex) -> Vec<InstalledGame> {
    let launcher = p.reg_str(Hive::LocalMachine, KEY, "InstallDir").map(|s| clean(&s));
    let installs = format!(r"{KEY}\Installs");
    let mut out = Vec::new();
    for id in p.reg_subkeys(Hive::LocalMachine, &installs) {
        let Some(dir) = p.reg_str(Hive::LocalMachine, &format!(r"{installs}\{id}"), "InstallDir") else { continue };
        let install_dir = clean(&dir);
        if !has_program(&install_dir) {
            continue;
        }
        let folder = install_dir.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        let key = idx
            .by_install_dir(&folder)
            .first()
            .cloned()
            .or_else(|| idx.by_title(&folder).map(str::to_string))
            .unwrap_or_else(|| format!("ubisoft:{id}"));
        let title = if key.starts_with("ubisoft:") { folder.clone() } else { key.clone() };
        let root = launcher
            .clone()
            .or_else(|| install_dir.parent().and_then(|g| g.parent()).map(PathBuf::from))
            .unwrap_or_default();
        out.push(InstalledGame { key, title, store: Store::Ubisoft, store_id: Some(id), install_dir, root, art: None });
    }
    out
}
