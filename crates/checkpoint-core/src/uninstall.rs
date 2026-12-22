//! What uninstalling may delete of Checkpoint's own files. Backups never are.

use std::path::{Path, PathBuf};

use crate::second_place::overlap;

/// What is in `data_dir`, except anything that is, holds or is inside one of `keep`.
pub fn removable(data_dir: &Path, keep: &[PathBuf]) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(data_dir).into_iter().flatten().flatten();
    entries.map(|e| e.path()).filter(|p| !keep.iter().any(|k| overlap(p, k))).collect()
}

#[cfg(test)]
#[path = "uninstall_tests.rs"]
mod tests;
