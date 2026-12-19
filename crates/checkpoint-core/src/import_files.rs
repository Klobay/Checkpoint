//! Build a save from files the user picked, such as a manual copy of a save file.
//! The files are placed where the game's own save files live: a picked file is
//! matched by name (or by its path inside a picked folder) to the save files found
//! on disk, which gives the save location and any sub-folder (e.g. an account id).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};

use crate::detect::{SaveFile, SaveSet};
use crate::{Error, Result};

/// `(path relative to the pick, absolute path)` for every file picked.
fn collect(picked: &[PathBuf]) -> Result<Vec<(String, PathBuf)>> {
    let mut out = Vec::new();
    for p in picked {
        if p.is_dir() {
            for e in walkdir::WalkDir::new(p).into_iter().filter_map(|e| e.ok()).filter(|e| e.file_type().is_file()) {
                let rel = e.path().strip_prefix(p).unwrap_or(e.path()).to_string_lossy().replace('\\', "/");
                out.push((rel, e.path().to_path_buf()));
            }
        } else if p.is_file() {
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            out.push((name, p.clone()));
        } else {
            return Err(Error::msg(format!("{} can't be read.", p.display())));
        }
    }
    if out.is_empty() {
        return Err(Error::msg("There are no files in what you picked."));
    }
    Ok(out)
}

/// Where a picked path would go, judged from one live file: `(root, prefix)`.
fn placement(live_rel: &str, picked_rel: &str) -> Option<String> {
    let (l, r) = (live_rel.to_lowercase(), picked_rel.to_lowercase());
    if l == r {
        return Some(String::new());
    }
    if !l.ends_with(&format!("/{r}")) {
        return None;
    }
    let keep = live_rel.chars().count() - picked_rel.chars().count();
    Some(live_rel.chars().take(keep).collect())
}

pub fn saves_from_files(live: &SaveSet, picked: &[PathBuf]) -> Result<SaveSet> {
    let files = collect(picked)?;
    let mut votes: HashMap<(usize, String), usize> = HashMap::new();
    for (rel, _) in &files {
        for f in &live.files {
            if let Some(prefix) = placement(&f.rel, rel) {
                *votes.entry((f.root, prefix)).or_default() += 1;
            }
        }
    }
    let (root, prefix) = match votes.into_iter().max_by(|a, b| a.1.cmp(&b.1).then(b.0 .1.len().cmp(&a.0 .1.len()))) {
        Some((place, _)) => place,
        None if !live.files.is_empty() => {
            let mut names: Vec<String> = live
                .files
                .iter()
                .filter_map(|f| Path::new(&f.rel).file_name().map(|n| n.to_string_lossy().into_owned()))
                .collect();
            names.sort();
            names.dedup();
            names.truncate(3);
            return Err(Error::msg(format!(
                "None of these files look like this game's saves. Its save files are named like {}.",
                names.join(", ")
            )));
        }
        None if live.roots.len() == 1 => (0, String::new()),
        None => {
            return Err(Error::msg(
                "Checkpoint doesn't know where this game keeps its saves yet. Add its save folder first.",
            ))
        }
    };
    let mut out = SaveSet { roots: live.roots.clone(), files: Vec::new(), registry_keys: Vec::new() };
    for (rel, abs) in files {
        let meta = std::fs::metadata(&abs)?;
        out.files.push(SaveFile {
            root,
            rel: format!("{prefix}{rel}"),
            size: meta.len(),
            modified: meta.modified().map(DateTime::<Utc>::from).unwrap_or_else(|_| Utc::now()),
            abs,
        });
    }
    Ok(out)
}

#[cfg(test)]
#[path = "import_files_tests.rs"]
mod tests;
