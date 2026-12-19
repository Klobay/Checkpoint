//! GOG: `HKLM\SOFTWARE\WOW6432Node\GOG.com\Games\<id>`.

use std::path::PathBuf;

use super::{InstalledGame, Store};
use crate::manifest::ManifestIndex;
use crate::platform::{Hive, Platform};

const KEY: &str = r"SOFTWARE\WOW6432Node\GOG.com\Games";

pub fn detect(p: &dyn Platform, idx: &ManifestIndex) -> Vec<InstalledGame> {
    let mut out = Vec::new();
    for id in p.reg_subkeys(Hive::LocalMachine, KEY) {
        let sub = format!(r"{KEY}\{id}");
        let (Some(title), Some(path)) = (p.reg_str(Hive::LocalMachine, &sub, "gameName"), p.reg_str(Hive::LocalMachine, &sub, "path")) else {
            continue;
        };
        let install_dir = PathBuf::from(path);
        if !super::has_program(&install_dir) {
            continue;
        }
        let folder = install_dir.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        let key = id
            .parse::<u64>()
            .ok()
            .and_then(|n| idx.by_gog(n))
            .map(str::to_string)
            .or_else(|| idx.by_install_dir(&folder).first().cloned())
            .or_else(|| idx.by_title(&title).map(str::to_string))
            .unwrap_or_else(|| format!("gog:{id}"));
        out.push(InstalledGame {
            key,
            title,
            store: Store::Gog,
            store_id: Some(id),
            root: install_dir.parent().map(PathBuf::from).unwrap_or_default(),
            install_dir,
            art: None,
        });
    }
    out
}
