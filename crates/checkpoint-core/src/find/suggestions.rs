//! Folders suggested as a game's save folder, and the user's answers.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::library::ScannedGame;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Reason {
    Steam,
    Played,
    Name,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveSuggestion {
    pub path: PathBuf,
    pub reason: Reason,
    pub file_count: usize,
    pub size: u64,
    pub last_modified: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Found {
    pub path: PathBuf,
    pub reason: Reason,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GameSuggestions {
    #[serde(default)]
    pub found: Vec<Found>,
    #[serde(default)]
    pub rejected: Vec<PathBuf>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Suggestions {
    #[serde(default)]
    pub games: BTreeMap<String, GameSuggestions>,
}

/// How many suggestions a game shows at once.
const SHOWN: usize = 3;

impl Suggestions {
    /// Remember `paths` as guesses for a game. Rejected paths are skipped. True when
    /// anything is new (a new folder, or a better reason for a known one).
    pub fn offer(&mut self, key: &str, paths: &[PathBuf], reason: Reason) -> bool {
        let g = self.games.entry(key.to_string()).or_default();
        let mut news = false;
        for p in paths {
            if g.rejected.contains(p) {
                continue;
            }
            match g.found.iter_mut().find(|f| &f.path == p) {
                Some(f) if reason < f.reason => {
                    f.reason = reason;
                    news = true;
                }
                Some(_) => {}
                None => {
                    g.found.push(Found { path: p.clone(), reason });
                    news = true;
                }
            }
        }
        news
    }

    /// "Not this one": never suggest this folder for this game again.
    pub fn reject(&mut self, key: &str, path: &Path) {
        let g = self.games.entry(key.to_string()).or_default();
        g.found.retain(|f| f.path != path);
        if !g.rejected.iter().any(|r| r == path) {
            g.rejected.push(path.to_path_buf());
        }
    }

    /// "Use this folder": it is a save folder now, not a suggestion.
    pub fn accept(&mut self, key: &str, path: &Path) {
        if let Some(g) = self.games.get_mut(key) {
            g.found.retain(|f| f.path != path);
        }
    }

    /// What to show: folders that still exist, best reason first, at most three.
    pub fn for_game(&self, key: &str) -> Vec<(PathBuf, Reason)> {
        let Some(g) = self.games.get(key) else { return Vec::new() };
        let mut v: Vec<(PathBuf, Reason)> = g.found.iter().filter(|f| f.path.is_dir()).map(|f| (f.path.clone(), f.reason)).collect();
        v.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
        v.truncate(SHOWN);
        v
    }
}

/// Files, size and last change of a suggested folder, for the user to judge it by.
pub fn summarize(path: &Path, reason: Reason) -> SaveSuggestion {
    let mut out = SaveSuggestion { path: path.to_path_buf(), reason, file_count: 0, size: 0, last_modified: None };
    for e in walkdir::WalkDir::new(path).into_iter().filter_map(Result::ok).take(20_000) {
        if !e.file_type().is_file() {
            continue;
        }
        let Ok(meta) = e.metadata() else { continue };
        out.file_count += 1;
        out.size += meta.len();
        let modified = meta.modified().ok().map(DateTime::<Utc>::from);
        if modified > out.last_modified {
            out.last_modified = modified;
        }
    }
    out
}

/// Only installed games with no save folder found get guesses.
pub fn wanted_for(game: &ScannedGame) -> bool {
    game.info.store != crate::library::Store::SavesOnly && !game.info.install_dir.as_os_str().is_empty() && game.saves.roots.is_empty()
}

#[cfg(test)]
#[path = "suggestions_tests.rs"]
mod tests;
