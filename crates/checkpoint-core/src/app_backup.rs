//! Backups of Checkpoint's own setup: settings, hand-added games, playtime, favorites
//! and which games pause.
//!
//! They live in `<vault>/_checkpoint/`, so they travel with the vault. The
//! vault only reads `.checkpoint` files, so this folder never shows up as a game.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::library::{AppStore, CustomGame, Settings};
use crate::playtime::Playtime;
use crate::{Error, Result};

pub const DIR: &str = "_checkpoint";
pub const FORMAT: u32 = 1;
/// Settings backups kept; older ones are removed after each save.
pub const KEEP: usize = 10;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppBackup {
    pub format: u32,
    pub created: DateTime<Utc>,
    pub machine: String,
    pub settings: Settings,
    #[serde(default)]
    pub custom_games: Vec<CustomGame>,
    #[serde(default)]
    pub playtime: Playtime,
    #[serde(default)]
    pub favorites: Vec<String>,
    /// Games whose own choice differs from `Settings::pause_games`.
    #[serde(default)]
    pub pause_games: BTreeMap<String, bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppBackupInfo {
    pub path: PathBuf,
    pub created: DateTime<Utc>,
    pub machine: String,
    pub custom_count: usize,
}

impl AppBackupInfo {
    fn of(path: PathBuf, b: &AppBackup) -> AppBackupInfo {
        AppBackupInfo { path, created: b.created, machine: b.machine.clone(), custom_count: b.custom_games.len() }
    }
}

/// Write a settings backup into the vault and drop the oldest beyond [`KEEP`].
pub fn save(vault_dir: &Path, backup: &AppBackup) -> Result<AppBackupInfo> {
    let dir = vault_dir.join(DIR);
    std::fs::create_dir_all(&dir)?;
    let stem = format!("settings-{}", backup.created.format("%Y%m%d-%H%M%S"));
    let mut path = dir.join(format!("{stem}.json"));
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("{stem}-{n}.json"));
        n += 1;
    }
    let tmp = path.with_extension("json.partial");
    std::fs::write(&tmp, serde_json::to_vec_pretty(backup)?)?;
    crate::files::replace(&tmp, &path)?;
    for old in list(vault_dir).into_iter().skip(KEEP) {
        let _ = std::fs::remove_file(old.path);
    }
    Ok(AppBackupInfo::of(path, backup))
}

/// Settings backups in the vault, newest first. Unreadable files are skipped.
pub fn list(vault_dir: &Path) -> Vec<AppBackupInfo> {
    let Ok(rd) = std::fs::read_dir(vault_dir.join(DIR)) else { return vec![] };
    let mut out: Vec<AppBackupInfo> = rd
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            name.starts_with("settings-") && name.ends_with(".json")
        })
        .filter_map(|p| load(&p).ok().map(|b| AppBackupInfo::of(p, &b)))
        .collect();
    out.sort_by(|a, b| b.created.cmp(&a.created).then_with(|| b.path.cmp(&a.path)));
    out
}

pub fn load(path: &Path) -> Result<AppBackup> {
    let bytes = std::fs::read(path)?;
    serde_json::from_slice(&bytes).map_err(|e| {
        Error::msg(format!("This settings backup is damaged and can't be read. Pick another one. Details: {e}"))
    })
}

/// Load a settings backup, but only one stored in this vault's settings folder.
pub fn load_from_vault(vault_dir: &Path, path: &Path) -> Result<AppBackup> {
    let in_vault = path.parent() == Some(vault_dir.join(DIR).as_path())
        && path.components().all(|c| !matches!(c, std::path::Component::ParentDir));
    if !in_vault {
        return Err(Error::msg(format!(
            "That settings backup isn't in your backups folder. Pick one from the list. Details: {}",
            path.display()
        )));
    }
    load(path)
}

/// The settings and hand-added games to use after restoring `backup`.
/// This PC's vault folder and game-list update markers are kept; added games
/// are merged by key, with the backup's copy winning.
pub fn apply(current: &Settings, current_custom: &[CustomGame], backup: &AppBackup) -> (Settings, Vec<CustomGame>) {
    let settings = Settings {
        vault_dir: current.vault_dir.clone(),
        second_dir: current.second_dir.clone(),
        manifest_checked: current.manifest_checked,
        manifest_etag: current.manifest_etag.clone(),
        last_seen_version: current.last_seen_version.clone(),
        ..backup.settings.clone()
    };
    let mut games: Vec<CustomGame> = current_custom.to_vec();
    for g in &backup.custom_games {
        match games.iter_mut().find(|c| c.key == g.key) {
            Some(slot) => *slot = g.clone(),
            None => games.push(g.clone()),
        }
    }
    (settings, games)
}

/// Put back what isn't in [`Settings`]. Nothing on this PC is lost: favorites are joined,
/// and playtime keeps the copy with more time.
pub fn restore_extras(store: &AppStore, backup: &AppBackup) -> Result<()> {
    let mut playtime = store.load_playtime();
    playtime.merge(&backup.playtime);
    store.save_playtime(&playtime)?;
    let mut favorites = store.load_favorites();
    for key in &backup.favorites {
        if !favorites.contains(key) {
            favorites.push(key.clone());
        }
    }
    store.save_favorites(&favorites)?;
    let mut pause = store.load_pause_games();
    pause.extend(backup.pause_games.clone());
    store.save_pause_games(&pause)
}

/// Whether two backups hold the same things, whenever and wherever they were made.
pub fn same_content(a: &AppBackup, b: &AppBackup) -> bool {
    let plain = |s: &Settings| Settings { manifest_checked: None, manifest_etag: None, last_seen_version: String::new(), ..s.clone() };
    plain(&a.settings) == plain(&b.settings)
        && a.custom_games == b.custom_games
        && a.playtime == b.playtime
        && a.favorites == b.favorites
        && a.pause_games == b.pause_games
}

#[cfg(test)]
#[path = "app_backup_tests.rs"]
mod tests;
