//! Guesses for where a game saves: folders named like the game, and folders that
//! changed while it ran. Guesses are only ever suggested, never added on their own.
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};

use crate::paths::PathContext;

/// Most files any one guess walks through.
const MAX_ENTRIES: usize = 100_000;
const MAX_DEPTH: usize = 6;
/// Files a game writes just before Checkpoint notices it and just after it closes.
const SLACK_BEFORE: i64 = 5;
const SLACK_AFTER: i64 = 30;
const TOP: usize = 3;

const NOISE_EXTS: [&str; 6] = ["log", "tmp", "dmp", "mdmp", "etl", "pdb"];
const NOISE_DIRS: [&str; 13] =
    ["logs", "log", "cache", "caches", "shadercache", "shader_cache", "gpucache", "crashes", "crashdumps", "crashreports", "temp", "tmp", "webcache"];
/// Folders directly in AppData that belong to Windows, drivers, browsers and launchers.
const NOISE_TOP: [&str; 13] = [
    "microsoft",
    "packages",
    "d3dscache",
    "nvidia",
    "amd",
    "google",
    "mozilla",
    "steam",
    "epic",
    "epicgameslauncher",
    "gog.com",
    "ubisoft game launcher",
    "discord",
];

/// The usual places games save to, that exist on this PC.
pub fn search_folders(ctx: &PathContext) -> Vec<PathBuf> {
    let home = ctx.home.as_ref();
    let candidates = [
        ctx.documents.clone(),
        ctx.documents.as_ref().map(|d| d.join("My Games")),
        ctx.saved_games.clone().or_else(|| home.map(|h| h.join("Saved Games"))),
        ctx.app_data.clone(),
        ctx.local_app_data.clone(),
        ctx.local_app_data_low.clone().or_else(|| home.map(|h| h.join("AppData").join("LocalLow"))),
    ];
    let mut out: Vec<PathBuf> = Vec::new();
    for p in candidates.into_iter().flatten() {
        if p.is_dir() && !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

/// A path (relative to a search or install folder) that holds logs, caches, crash dumps
/// or another program's files rather than saves.
pub fn is_noise(rel: &Path) -> bool {
    let parts: Vec<String> = rel.components().map(|c| c.as_os_str().to_string_lossy().to_lowercase()).collect();
    if parts.first().is_some_and(|f| NOISE_TOP.contains(&f.as_str())) {
        return true;
    }
    if parts.iter().rev().skip(1).any(|p| NOISE_DIRS.contains(&p.as_str())) {
        return true;
    }
    let ext = rel.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    NOISE_EXTS.contains(&ext.as_str())
}

/// Folders one or two levels inside a search folder named like the game (`Roaming/<Game>`,
/// `LocalLow/<Publisher>/<Game>`) that hold at least one file that isn't noise.
pub fn by_name(search: &[PathBuf], names: &[String]) -> Vec<PathBuf> {
    let wanted: Vec<String> = names.iter().map(|n| crate::manifest::normalize_name(n)).filter(|n| n.len() >= 3).collect();
    let mut out = Vec::new();
    if wanted.is_empty() {
        return out;
    }
    let matches = |p: &Path| p.file_name().is_some_and(|n| wanted.contains(&crate::manifest::normalize_name(&n.to_string_lossy())));
    for base in search {
        for first in subdirs(base).into_iter().filter(|d| !search.contains(d)) {
            if matches(&first) {
                out.push(first.clone());
                continue;
            }
            out.extend(subdirs(&first).into_iter().filter(|d| matches(d)));
        }
    }
    out.retain(|d| holds_real_files(d));
    out.sort();
    out.dedup();
    out
}

fn subdirs(dir: &Path) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut v: Vec<PathBuf> = rd.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path()).collect();
    v.sort();
    v
}

fn holds_real_files(dir: &Path) -> bool {
    walkdir::WalkDir::new(dir)
        .max_depth(MAX_DEPTH)
        .into_iter()
        .filter_map(Result::ok)
        .take(5_000)
        .any(|e| e.file_type().is_file() && e.path().strip_prefix(dir).is_ok_and(|r| !is_noise(r)))
}

/// Names of the programs in a game's install folder (and one folder below), without
/// uninstallers, crash handlers and other helpers.
pub fn program_names(install: &Path) -> Vec<String> {
    let mut out: Vec<String> = walkdir::WalkDir::new(install)
        .max_depth(2)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file())
        .filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("exe")))
        .filter_map(|e| e.path().file_stem().map(|s| s.to_string_lossy().into_owned()))
        .filter(|n| !crate::detect::is_helper_exe(n))
        .collect();
    out.sort();
    out.dedup();
    out
}

/// Folders where files changed while the game ran, busiest first, at most three.
/// Files are grouped by their first folder inside a search folder (the install folder
/// is one group); each group suggests the deepest folder that holds all of its files.
pub fn changed_during(search: &[PathBuf], install: Option<&Path>, start: DateTime<Utc>, end: DateTime<Utc>) -> Vec<PathBuf> {
    let from = start - chrono::Duration::seconds(SLACK_BEFORE);
    let to = end + chrono::Duration::seconds(SLACK_AFTER);
    let mut budget = MAX_ENTRIES;
    // (group key, changed files)
    let mut groups: Vec<(PathBuf, Vec<PathBuf>)> = Vec::new();
    let mut walk = |base: &Path, whole_group: bool, budget: &mut usize| {
        let walker = walkdir::WalkDir::new(base).max_depth(MAX_DEPTH).into_iter().filter_entry(|e| {
            let p = e.path();
            if p == base {
                return true;
            }
            // Another search folder (My Games inside Documents) is walked on its own.
            if search.iter().any(|s| s == p) {
                return false;
            }
            !(e.file_type().is_dir() && p.strip_prefix(base).is_ok_and(|r| is_noise(&r.join("x"))))
        });
        for e in walker.filter_map(Result::ok) {
            if *budget == 0 {
                return;
            }
            *budget -= 1;
            if !e.file_type().is_file() {
                continue;
            }
            let Ok(rel) = e.path().strip_prefix(base) else { continue };
            if is_noise(rel) || rel.components().count() < 2 {
                continue;
            }
            let Some(modified) = e.metadata().ok().and_then(|m| m.modified().ok()).map(DateTime::<Utc>::from) else { continue };
            if modified < from || modified > to {
                continue;
            }
            let key = if whole_group { base.to_path_buf() } else { base.join(rel.components().next().unwrap()) };
            match groups.iter_mut().find(|(k, _)| *k == key) {
                Some((_, files)) => files.push(e.path().to_path_buf()),
                None => groups.push((key, vec![e.path().to_path_buf()])),
            }
        }
    };
    for base in search {
        walk(base, false, &mut budget);
    }
    if let Some(install) = install {
        walk(install, true, &mut budget);
    }
    let mut ranked: Vec<(usize, PathBuf)> = groups
        .into_iter()
        .filter_map(|(_, files)| {
            let folder = common_folder(&files)?;
            let shared = search.contains(&folder) || install.is_some_and(|i| i == folder);
            (!shared).then_some((files.len(), folder))
        })
        .collect();
    ranked.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    ranked.into_iter().take(TOP).map(|(_, f)| f).collect()
}

/// The deepest folder holding every file.
fn common_folder(files: &[PathBuf]) -> Option<PathBuf> {
    let mut common = files.first()?.parent()?.to_path_buf();
    for f in &files[1..] {
        while !f.starts_with(&common) {
            common = common.parent()?.to_path_buf();
        }
    }
    Some(common)
}

#[cfg(test)]
#[path = "guess_tests.rs"]
mod tests;
