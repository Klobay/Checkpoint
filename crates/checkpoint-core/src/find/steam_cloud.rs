//! Steam Cloud's list of synced files (`userdata/<user>/<appid>/remotecache.vdf`).
use std::path::{Path, PathBuf};

use crate::detect::vdf::Vdf;
use crate::detect::SaveSet;
use crate::paths::{templatize, PathContext};

#[derive(Debug, Clone, PartialEq)]
pub struct CloudFile {
    pub name: String,
    pub root: u32,
}

/// The files listed in a `remotecache.vdf`. Header values (`ChangeNumber`, `ostype`) are
/// plain strings; every block is a file with its `root` number.
pub fn parse_remotecache(text: &str) -> Vec<CloudFile> {
    let Some(doc) = crate::detect::vdf::parse(text) else { return Vec::new() };
    // The document is `"<appid>" { ... }`.
    let body = doc.entries().first().map(|(_, v)| v);
    let Some(body) = body else { return Vec::new() };
    body.entries()
        .iter()
        .filter(|(_, v)| matches!(v, Vdf::Obj(_)))
        .map(|(name, v)| CloudFile {
            name: name.clone(),
            root: v.get("root").and_then(Vdf::as_str).and_then(|r| r.trim().parse().ok()).unwrap_or(0),
        })
        .collect()
}

/// The folders a Steam Cloud file name can be relative to.
#[derive(Debug, Clone, Default)]
pub struct Bases {
    /// `userdata/<user>/<appid>/remote`: Steam's own folder for the game (root 0).
    pub remote: Option<PathBuf>,
    pub install: Option<PathBuf>,
    pub documents: Option<PathBuf>,
    pub saved_games: Option<PathBuf>,
    pub roaming: Option<PathBuf>,
    pub local: Option<PathBuf>,
    pub local_low: Option<PathBuf>,
}

impl Bases {
    pub fn new(ctx: &PathContext, remote: Option<PathBuf>, install: Option<PathBuf>) -> Bases {
        Bases {
            remote,
            install,
            documents: ctx.documents.clone(),
            saved_games: ctx.saved_games.clone().or_else(|| ctx.home.as_ref().map(|h| h.join("Saved Games"))),
            roaming: ctx.app_data.clone(),
            local: ctx.local_app_data.clone(),
            local_low: ctx.local_app_data_low.clone().or_else(|| ctx.home.as_ref().map(|h| h.join("AppData").join("LocalLow"))),
        }
    }

    fn token(&self, name: &str) -> Option<&PathBuf> {
        let t = name.to_ascii_lowercase();
        match t.as_str() {
            "winmydocuments" => self.documents.as_ref(),
            "winsavedgames" => self.saved_games.as_ref(),
            "winappdataroaming" => self.roaming.as_ref(),
            "winappdatalocal" => self.local.as_ref(),
            "winappdatalocallow" => self.local_low.as_ref(),
            "gameinstall" => self.install.as_ref(),
            "steamclouddocuments" => self.remote.as_ref(),
            _ => None,
        }
    }

    /// Folders that hold many programs' files: never added or suggested whole.
    fn shared(&self, dir: &Path) -> bool {
        [&self.documents, &self.saved_games, &self.roaming, &self.local, &self.local_low, &self.install]
            .into_iter()
            .flatten()
            .any(|b| b == dir)
    }
}

/// Folders found from Steam's list: `folders` are certain, `ambiguous` are folders where
/// the same file exists in more than one place (for the user to confirm).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Located {
    pub folders: Vec<PathBuf>,
    pub ambiguous: Vec<PathBuf>,
}

/// Find each listed file on disk. A file counts only where it exists.
pub fn locate(files: &[CloudFile], bases: &Bases) -> Located {
    let mut out = Located::default();
    for f in files {
        let name = f.name.replace('\\', "/");
        let tokened = name.strip_prefix('%').and_then(|rest| rest.split_once('%'));
        let tries: Vec<(&PathBuf, &str)> = match tokened {
            Some((token, rel)) => bases.token(token).map(|b| (b, rel)).into_iter().collect(),
            None if f.root == 0 => bases.remote.iter().map(|b| (b, name.as_str())).collect(),
            None => [&bases.documents, &bases.saved_games, &bases.roaming, &bases.local, &bases.local_low, &bases.install]
                .into_iter()
                .flatten()
                .map(|b| (b, name.as_str()))
                .collect(),
        };
        let found: Vec<PathBuf> = tries
            .into_iter()
            .map(|(b, rel)| b.join(rel.trim_start_matches('/')))
            .filter(|p| p.is_file())
            .filter_map(|p| p.parent().map(Path::to_path_buf))
            .filter(|dir| !bases.shared(dir))
            .collect();
        match found.len() {
            0 => {}
            1 => out.folders.extend(found),
            _ => out.ambiguous.extend(found),
        }
    }
    out.folders = collapse(out.folders);
    let folders = out.folders.clone();
    out.ambiguous = collapse(out.ambiguous).into_iter().filter(|a| !folders.iter().any(|f| a.starts_with(f))).collect();
    out
}

/// Sorted, without duplicates or folders inside another listed folder.
fn collapse(mut dirs: Vec<PathBuf>) -> Vec<PathBuf> {
    dirs.sort();
    dirs.dedup();
    let all = dirs.clone();
    dirs.retain(|d| !all.iter().any(|o| o != d && d.starts_with(o)));
    dirs
}

/// What Steam Cloud syncs for `appid`, for every Steam user on this PC.
pub fn cloud_folders(steam: &Path, appid: u32, install: Option<&Path>, ctx: &PathContext) -> Located {
    let mut out = Located::default();
    let Ok(users) = std::fs::read_dir(steam.join("userdata")) else { return out };
    for user in users.flatten() {
        let dir = user.path().join(appid.to_string());
        let Ok(text) = std::fs::read_to_string(dir.join("remotecache.vdf")) else { continue };
        let bases = Bases::new(ctx, Some(dir.join("remote")), install.map(Path::to_path_buf));
        let found = locate(&parse_remotecache(&text), &bases);
        out.folders.extend(found.folders);
        out.ambiguous.extend(found.ambiguous);
    }
    out.folders = collapse(out.folders);
    let folders = out.folders.clone();
    out.ambiguous = collapse(out.ambiguous).into_iter().filter(|a| !folders.iter().any(|f| a.starts_with(f))).collect();
    out
}

/// Add the certain folders that the save set doesn't already cover.
pub fn add_cloud_folders(set: &mut SaveSet, located: &Located, ctx: &PathContext) {
    for dir in &located.folders {
        if set.roots.iter().any(|r| dir.starts_with(&r.path)) {
            continue;
        }
        set.add_dir(&templatize(dir, ctx), dir);
    }
}

#[cfg(test)]
#[path = "steam_cloud_tests.rs"]
mod tests;
