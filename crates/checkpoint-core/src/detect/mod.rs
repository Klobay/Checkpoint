//! Game detection (launchers, registry, folder scan) and save discovery.

pub mod epic;
pub mod folders;
pub mod gog;
pub mod steam;
pub mod uninstall;
pub mod vdf;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::manifest::{Manifest, ManifestIndex, SlimGame};
use crate::paths::{expand, has_glob, resolve_glob, PathContext};
use crate::platform::Platform;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Store {
    Steam,
    Epic,
    Gog,
    Ea,
    Ubisoft,
    #[serde(rename = "battlenet")]
    BattleNet,
    Xbox,
    Other,
    Manual,
    #[serde(rename = "savesonly")]
    SavesOnly,
}

impl Store {
    pub fn as_str(&self) -> &'static str {
        match self {
            Store::Steam => "steam",
            Store::Epic => "epic",
            Store::Gog => "gog",
            Store::Ea => "ea",
            Store::Ubisoft => "ubisoft",
            Store::BattleNet => "battlenet",
            Store::Xbox => "xbox",
            Store::Other => "other",
            Store::Manual => "manual",
            Store::SavesOnly => "savesonly",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InstalledGame {
    /// Manifest key, or `<store>:<id>` for games the save database doesn't know.
    pub key: String,
    pub title: String,
    pub store: Store,
    pub store_id: Option<String>,
    pub install_dir: PathBuf,
    /// Store root used for `<root>` (Steam install dir for Steam games).
    pub root: PathBuf,
    pub art: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaveRoot {
    /// Portable template, e.g. `<winAppData>/Studio/Game`.
    pub template: String,
    pub path: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaveFile {
    pub root: usize,
    /// Path relative to the root, `/`-separated.
    pub rel: String,
    pub abs: PathBuf,
    pub size: u64,
    pub modified: DateTime<Utc>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SaveSet {
    pub roots: Vec<SaveRoot>,
    pub files: Vec<SaveFile>,
    pub registry_keys: Vec<String>,
}

impl SaveSet {
    pub fn total_size(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }
    pub fn last_modified(&self) -> Option<DateTime<Utc>> {
        self.files.iter().map(|f| f.modified).max()
    }
    pub fn is_empty(&self) -> bool {
        self.files.is_empty() && self.registry_keys.is_empty()
    }

    /// Add every file under `root_path` (or `root_path` itself if it is a file is not
    /// allowed: callers pass directories) to the set, using `template` for the root.
    pub fn add_dir(&mut self, template: &str, root_path: &std::path::Path) {
        let idx = self.root_index(template, root_path);
        for entry in walkdir::WalkDir::new(root_path).follow_links(false).into_iter().filter_map(Result::ok) {
            if entry.file_type().is_file() {
                self.push_file(idx, entry.path());
            }
        }
    }

    fn root_index(&mut self, template: &str, path: &std::path::Path) -> usize {
        if let Some(i) = self.roots.iter().position(|r| r.path == path) {
            return i;
        }
        self.roots.push(SaveRoot { template: template.to_string(), path: path.to_path_buf() });
        self.roots.len() - 1
    }

    fn push_file(&mut self, root: usize, abs: &std::path::Path) {
        if self.files.iter().any(|f| f.abs == abs) {
            return;
        }
        let Ok(meta) = std::fs::metadata(abs) else { return };
        let Ok(rel) = abs.strip_prefix(&self.roots[root].path) else { return };
        let rel = rel.to_string_lossy().replace('\\', "/");
        let modified = meta.modified().map(DateTime::<Utc>::from).unwrap_or_else(|_| Utc::now());
        self.files.push(SaveFile { root, rel, abs: abs.to_path_buf(), size: meta.len(), modified });
    }
}

/// The glob-free leading part of a template, treating `<storeUserId>` as a wildcard.
fn template_static_prefix(template: &str) -> String {
    let mut parts = Vec::new();
    for seg in template.split('/') {
        if has_glob(seg) || seg.contains("<storeUserId>") || seg.contains("<storeGameId>") {
            break;
        }
        parts.push(seg);
    }
    parts.join("/")
}

/// Find existing save files for a game. `ctx` must already be bound to the game's
/// install (`PathContext::for_game`) for `<base>`/`<root>` templates to resolve.
pub fn find_saves(game: &SlimGame, ctx: &PathContext) -> SaveSet {
    let mut set = SaveSet::default();
    for file in &game.files {
        let Some(pattern) = expand(&file.path, ctx) else { continue };
        let globbed = has_glob(&pattern);
        let prefix_t = template_static_prefix(&file.path);
        for m in resolve_glob(&pattern) {
            if m.is_dir() {
                if globbed {
                    // Directory matched by a wildcard: root at the static prefix so the
                    // wildcard part stays in the relative path.
                    let Some(prefix_p) = expand(&prefix_t, ctx) else { continue };
                    let root_path = PathBuf::from(prefix_p);
                    let idx = set.root_index(&prefix_t, &root_path);
                    for e in walkdir::WalkDir::new(&m).into_iter().filter_map(Result::ok) {
                        if e.file_type().is_file() {
                            set.push_file(idx, e.path());
                        }
                    }
                } else {
                    set.add_dir(&file.path, &m);
                }
            } else if m.is_file() {
                let (root_t, root_p) = if globbed {
                    let Some(prefix_p) = expand(&prefix_t, ctx) else { continue };
                    (prefix_t.clone(), PathBuf::from(prefix_p))
                } else {
                    let parent_t = file.path.rsplit_once('/').map(|(a, _)| a.to_string()).unwrap_or_default();
                    (parent_t, m.parent().map(PathBuf::from).unwrap_or_default())
                };
                let idx = set.root_index(&root_t, &root_p);
                set.push_file(idx, &m);
            }
        }
    }
    set.registry_keys = game.registry.clone();
    set
}

fn needs_install(template: &str) -> bool {
    template.contains("<base>") || template.contains("<root>") || template.contains("<game>")
}

/// Games from the database that have saves on disk but were not detected as installed.
pub fn detect_saves_only(m: &Manifest, ctx: &PathContext, skip: &HashSet<String>) -> Vec<(String, SaveSet)> {
    let mut out = Vec::new();
    for (key, game) in &m.games {
        if skip.contains(key) {
            continue;
        }
        let portable: Vec<_> = game.files.iter().filter(|f| !needs_install(&f.path)).cloned().collect();
        if portable.is_empty() {
            continue;
        }
        // Cheap existence check on the static prefix before globbing.
        let any_prefix = portable.iter().any(|f| {
            expand(&template_static_prefix(&f.path), ctx).is_some_and(|p| std::path::Path::new(&p).exists())
        });
        if !any_prefix {
            continue;
        }
        let slim = SlimGame { files: portable, ..Default::default() };
        let saves = find_saves(&slim, ctx);
        if !saves.files.is_empty() {
            out.push((key.clone(), saves));
        }
    }
    out
}

/// Run every scanner and merge results: one entry per game key, launcher results
/// first (Steam, Epic, GOG, installed apps), then the folder scan.
pub fn detect_installed(p: &dyn Platform, idx: &ManifestIndex, extra_roots: &[PathBuf]) -> Vec<InstalledGame> {
    let mut all = steam::detect(p, idx);
    all.extend(epic::detect(p, idx));
    all.extend(gog::detect(p, idx));
    all.extend(uninstall::detect(p, idx));
    all.extend(folders::detect(p, idx, extra_roots));

    let mut seen_keys = HashSet::new();
    let mut seen_dirs: HashMap<String, ()> = HashMap::new();
    let norm = |p: &PathBuf| p.to_string_lossy().replace('\\', "/").trim_end_matches('/').to_lowercase();
    let mut out = Vec::new();
    for g in all {
        let d = norm(&g.install_dir);
        if seen_dirs.contains_key(&d) || !seen_keys.insert(g.key.clone()) {
            continue;
        }
        seen_dirs.insert(d, ());
        out.push(g);
    }
    out
}

#[cfg(test)]
mod tests;
