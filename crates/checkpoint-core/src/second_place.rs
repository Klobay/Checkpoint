//! A second folder every backup is copied to, so one broken drive doesn't take them all.
//! It is a complete backups folder of its own: another PC can use it as it is.
//!
//! Backups are only ever added there, and its own automatic ones thinned. Emptying or
//! losing the first folder deletes nothing in the second.

use std::collections::{BTreeMap, HashSet};
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};

use chrono::Utc;

use crate::app_backup;
use crate::archive::ArchiveReader;
use crate::vault::{thin, BackupEntry, Vault};
use crate::{Error, Result};

/// Folder made inside the one the user picks.
pub const FOLDER: &str = "Checkpoint backups";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SyncReport {
    pub copied: usize,
    /// Backups that are damaged in the first folder, so there was nothing good to copy.
    pub failed: usize,
}

/// `path` for comparing: links followed as far as it exists, letter case ignored.
fn comparable(path: &Path) -> PathBuf {
    let mut plain = PathBuf::new();
    for c in std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf()).components() {
        match c {
            Component::ParentDir => {
                plain.pop();
            }
            Component::CurDir => {}
            c => plain.push(c),
        }
    }
    let mut rest: Vec<OsString> = Vec::new();
    let mut base = plain.as_path();
    let real = loop {
        if let Ok(real) = std::fs::canonicalize(base) {
            break real;
        }
        match (base.parent(), base.file_name()) {
            (Some(parent), Some(name)) => {
                rest.push(name.to_os_string());
                base = parent;
            }
            _ => break base.to_path_buf(),
        }
    };
    let full = rest.iter().rev().fold(real, |p, name| p.join(name));
    PathBuf::from(full.to_string_lossy().to_lowercase())
}

/// Whether `a` is `b`, holds it or is inside it.
pub fn overlap(a: &Path, b: &Path) -> bool {
    let (a, b) = (comparable(a), comparable(b));
    a.starts_with(&b) || b.starts_with(&a)
}

/// Whether `second` can be the second place for the backups in `first`.
pub fn check(first: &Path, second: &Path) -> Result<()> {
    if overlap(first, second) {
        return Err(Error::msg("Pick a folder outside your backups folder."));
    }
    Ok(())
}

/// The folder to use when the user picks `picked`: itself when it already holds
/// Checkpoint's backups, otherwise a new folder inside it.
pub fn folder_in(picked: &Path) -> PathBuf {
    let used = picked.join("index.json").is_file() || picked.file_name().is_some_and(|n| n.eq_ignore_ascii_case(FOLDER));
    if used {
        picked.to_path_buf()
    } else {
        picked.join(FOLDER)
    }
}

/// Backups still to copy, newest first. Ones thinning would remove there right away
/// aren't copied at all.
fn missing(first: &Vault, there: &Vault, keep: usize) -> Result<Vec<BackupEntry>> {
    let have = there.list()?;
    let names: HashSet<PathBuf> = have.iter().filter_map(|e| there.relative(e)).collect();
    let mut wanted = first.list()?;
    wanted.retain(|e| first.relative(e).is_some_and(|p| !names.contains(&p)));
    if wanted.is_empty() {
        return Ok(wanted);
    }
    let mut games: BTreeMap<&str, Vec<BackupEntry>> = BTreeMap::new();
    for e in have.iter().chain(&wanted) {
        games.entry(e.game_key.as_str()).or_default().push(e.clone());
    }
    let mut dropped = HashSet::new();
    for mut all in games.into_values() {
        all.sort_by(|a, b| b.created.cmp(&a.created));
        dropped.extend(thin(&all, keep, Utc::now()));
    }
    wanted.retain(|e| !dropped.contains(&e.id));
    Ok(wanted)
}

/// How many backups `sync` would copy. An error when the second place isn't there.
pub fn waiting(first: &Vault, second: &Path, keep: usize) -> Result<usize> {
    Ok(missing(first, &Vault::open(second)?, keep)?.len())
}

enum Copy {
    Done,
    /// Damaged in the first folder.
    Damaged,
    /// Deleted there meanwhile.
    Gone,
}

/// Copy one backup: its files first, then the backup file, then the list entry, so a
/// copy that is cut off never shows up as a backup.
fn copy(first: &Vault, there: &Vault, entry: &BackupEntry) -> Result<Copy> {
    let unreadable = || if entry.path.is_file() { Copy::Damaged } else { Copy::Gone };
    let Ok(mut reader) = ArchiveReader::open(&entry.path) else { return Ok(unreadable()) };
    if reader.is_stored() {
        let (from, to) = (first.objects(), there.objects());
        for f in &reader.manifest.files {
            if to.keep(&f.sha256) {
                continue;
            }
            // Looked at first, so a failure below is about the second place.
            if !from.is_intact(&f.sha256) {
                return Ok(unreadable());
            }
            let (hash, _) = to.put_reader(&mut from.open(&f.sha256)?)?;
            if !hash.eq_ignore_ascii_case(&f.sha256) {
                return Err(Error::msg("A file changed while it was copied to the second place. It will be tried again."));
            }
        }
    } else if reader.verify().is_err() {
        return Ok(unreadable());
    }
    drop(reader);
    let Ok(bytes) = std::fs::File::open(&entry.path) else { return Ok(unreadable()) };
    there.add_copy(first, entry, bytes)?;
    Ok(Copy::Done)
}

/// Copy what is new in `first` to the folder `second`. `step(done, total)` is called
/// before each backup; returning false stops there, and the next run goes on.
pub fn sync(first: &Vault, second: &Path, keep: usize, step: &mut dyn FnMut(usize, usize) -> bool) -> Result<SyncReport> {
    let there = Vault::open(second)?;
    let todo = missing(first, &there, keep)?;
    let mut report = SyncReport::default();
    for (n, entry) in todo.iter().enumerate() {
        if !step(n, todo.len()) {
            break;
        }
        match copy(first, &there, entry)? {
            Copy::Done => report.copied += 1,
            Copy::Damaged => report.failed += 1,
            Copy::Gone => {}
        }
    }
    copy_settings(first, &there)?;
    there.follow(first)?;
    let mut keys: Vec<String> = there.list()?.into_iter().map(|e| e.game_key).collect();
    keys.sort();
    keys.dedup();
    for key in keys {
        // When the newest can't be read back, the older ones stay.
        let _ = there.apply_retention(&key, keep);
    }
    Ok(report)
}

/// Checkpoint's own settings backups: the newest ones of both folders.
fn copy_settings(first: &Vault, there: &Vault) -> Result<()> {
    let files = |v: &Vault| -> Vec<OsString> {
        let rd = std::fs::read_dir(v.root.join(app_backup::DIR)).into_iter().flatten().flatten();
        rd.map(|e| e.file_name())
            .filter(|n| {
                let n = n.to_string_lossy();
                n.starts_with("settings-") && n.ends_with(".json")
            })
            .collect()
    };
    let (ours, theirs) = (files(first), files(there));
    // The names hold the time they were made.
    let mut all: Vec<&OsString> = ours.iter().chain(theirs.iter().filter(|n| !ours.contains(n))).collect();
    all.sort_by(|a, b| b.cmp(a));
    let to = there.root.join(app_backup::DIR);
    for (n, name) in all.into_iter().enumerate() {
        let dest = to.join(name);
        if n >= app_backup::KEEP {
            let _ = std::fs::remove_file(dest);
        } else if !dest.exists() {
            std::fs::create_dir_all(&to)?;
            let tmp = dest.with_extension("json.partial");
            std::fs::copy(first.root.join(app_backup::DIR).join(name), &tmp)?;
            crate::files::replace(&tmp, &dest)?;
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "second_place_tests.rs"]
mod tests;
