//! Steam: registry → libraryfolders.vdf → appmanifest_*.acf.

use std::path::{Path, PathBuf};

use super::{vdf, InstalledGame, Store};
use crate::manifest::ManifestIndex;
use crate::platform::{Hive, Platform};

const NOT_GAMES: [&str; 5] = ["redistributable", "steamworks", "proton", "steam linux runtime", "steamvr"];

pub fn steam_root(p: &dyn Platform) -> Option<PathBuf> {
    p.reg_str(Hive::CurrentUser, r"Software\Valve\Steam", "SteamPath")
        .or_else(|| p.reg_str(Hive::LocalMachine, r"SOFTWARE\WOW6432Node\Valve\Steam", "InstallPath"))
        .or_else(|| p.reg_str(Hive::LocalMachine, r"SOFTWARE\Valve\Steam", "InstallPath"))
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
}

pub fn libraries(steam: &Path) -> Vec<PathBuf> {
    let mut libs = vec![steam.to_path_buf()];
    if let Some(doc) = std::fs::read_to_string(steam.join("steamapps/libraryfolders.vdf")).ok().and_then(|s| vdf::parse(&s)) {
        let root = doc.get("libraryfolders").or_else(|| doc.get("LibraryFolders"));
        for (key, entry) in root.map(|r| r.entries()).unwrap_or(&[]) {
            if !key.chars().all(|c| c.is_ascii_digit()) {
                continue;
            }
            let path = entry.get("path").and_then(vdf::Vdf::as_str).or_else(|| entry.as_str());
            if let Some(p) = path {
                let pb = PathBuf::from(p);
                if pb.is_dir() && !libs.iter().any(|l| same_path(l, &pb)) {
                    libs.push(pb);
                }
            }
        }
    }
    libs
}

/// Steam Cloud keeps this game's saves: a `remotecache.vdf` exists for it under any
/// Steam user on this PC.
pub fn has_cloud(steam: &Path, appid: &str) -> bool {
    std::fs::read_dir(steam.join("userdata"))
        .map(|users| users.flatten().any(|u| u.path().join(appid).join("remotecache.vdf").is_file()))
        .unwrap_or(false)
}

/// When Steam last started this game, from any Steam user on this PC
/// (`userdata/<user>/config/localconfig.vdf`, `apps/<appid>/LastPlayed`).
pub fn last_played(steam: &Path, appid: &str) -> Option<chrono::DateTime<chrono::Utc>> {
    let users = std::fs::read_dir(steam.join("userdata")).ok()?;
    users
        .flatten()
        .filter_map(|u| std::fs::read_to_string(u.path().join("config/localconfig.vdf")).ok())
        .filter_map(|s| vdf::parse(&s))
        .filter_map(|doc| {
            let secs = doc
                .get("UserLocalConfigStore")?
                .get("Software")?
                .get("Valve")?
                .get("Steam")?
                .get("apps")?
                .get(appid)?
                .get("LastPlayed")?
                .as_str()?
                .parse::<i64>()
                .ok()?;
            chrono::DateTime::from_timestamp(secs, 0)
        })
        .max()
}

fn same_path(a: &Path, b: &Path) -> bool {
    let n = |p: &Path| p.to_string_lossy().replace('\\', "/").trim_end_matches('/').to_lowercase();
    n(a) == n(b)
}

/// Cover art from Steam's local library cache (flat or per-app folder layout).
pub fn find_art(steam: &Path, appid: &str) -> Option<PathBuf> {
    library_image(steam, appid, "library_600x900")
}

/// The wide background image ("hero") from Steam's local library cache.
pub fn find_hero(steam: &Path, appid: &str) -> Option<PathBuf> {
    library_image(steam, appid, "library_hero")
}

/// The game's logo (its name as artwork, transparent) from Steam's local library cache.
pub fn find_logo(steam: &Path, appid: &str) -> Option<PathBuf> {
    library_image(steam, appid, "logo")
}

/// An image named `name` (or `name_2x`) in Steam's library cache; never the blurred copy.
fn library_image(steam: &Path, appid: &str, name: &str) -> Option<PathBuf> {
    let cache = steam.join("appcache/librarycache");
    for ext in ["jpg", "png"] {
        let flat = cache.join(format!("{appid}_{name}.{ext}"));
        if flat.is_file() {
            return Some(flat);
        }
    }
    let dir = cache.join(appid);
    if dir.is_dir() {
        for entry in walkdir::WalkDir::new(&dir).max_depth(2).into_iter().filter_map(Result::ok) {
            let file = entry.file_name().to_string_lossy();
            if file.starts_with(name) && !file.contains("blur") && entry.file_type().is_file() {
                return Some(entry.into_path());
            }
        }
    }
    None
}

pub fn detect(p: &dyn Platform, idx: &ManifestIndex) -> Vec<InstalledGame> {
    let Some(steam) = steam_root(p) else { return vec![] };
    let mut out = Vec::new();
    for lib in libraries(&steam) {
        let Ok(rd) = std::fs::read_dir(lib.join("steamapps")) else { continue };
        for entry in rd.filter_map(Result::ok) {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !(name.starts_with("appmanifest_") && name.ends_with(".acf")) {
                continue;
            }
            let Some(doc) = std::fs::read_to_string(entry.path()).ok().and_then(|s| vdf::parse(&s)) else { continue };
            let Some(state) = doc.get("AppState") else { continue };
            let field = |k: &str| state.get(k).and_then(vdf::Vdf::as_str).map(str::to_string);
            let (Some(appid), Some(title), Some(dir)) = (field("appid"), field("name"), field("installdir")) else { continue };
            let lower = title.to_lowercase();
            if NOT_GAMES.iter().any(|n| lower.contains(n)) {
                continue;
            }
            // StateFlags bit 4 = fully installed (6 = installed, update queued). Older
            // manifests without the field are judged by the folder alone.
            if let Some(flags) = field("StateFlags").and_then(|f| f.parse::<u32>().ok()) {
                if flags & 4 == 0 {
                    continue;
                }
            }
            let install_dir = lib.join("steamapps").join("common").join(&dir);
            if !super::has_program(&install_dir) {
                continue;
            }
            let key = appid
                .parse::<u32>()
                .ok()
                .and_then(|id| idx.by_steam(id))
                .map(str::to_string)
                .or_else(|| idx.by_install_dir(&dir).first().cloned())
                .or_else(|| idx.by_title(&title).map(str::to_string))
                .unwrap_or_else(|| format!("steam:{appid}"));
            out.push(InstalledGame {
                key,
                title,
                store: Store::Steam,
                art: find_art(&steam, &appid),
                store_id: Some(appid),
                install_dir,
                root: steam.clone(),
            });
        }
    }
    out
}
