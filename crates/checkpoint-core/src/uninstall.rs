//! What uninstalling may delete of Checkpoint's own files. Backups never are.

use std::path::{Path, PathBuf};

use crate::second_place::overlap;

/// What is in `data_dir`, except anything that is, holds or is inside one of `keep`, and
/// anything with backup files in it, whether a setting names it or not.
pub fn removable(data_dir: &Path, keep: &[PathBuf]) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(data_dir).into_iter().flatten().flatten();
    entries.map(|e| e.path()).filter(|p| !keep.iter().any(|k| overlap(p, k)) && !holds_backups(p)).collect()
}

/// Also true when it can't be read completely: then it stays.
fn holds_backups(path: &Path) -> bool {
    walkdir::WalkDir::new(path).into_iter().any(|e| match e {
        Ok(e) => e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("checkpoint")),
        Err(_) => true,
    })
}

#[cfg(test)]
#[path = "uninstall_tests.rs"]
mod tests;
