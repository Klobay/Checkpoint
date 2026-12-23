//! File operations that put up with Windows: a virus scanner or a syncing program can hold
//! a file for a moment, and a read-only file refuses to be replaced or deleted.

use std::io::{self, ErrorKind};
use std::path::Path;
use std::time::Duration;

/// Waits between tries, 1.5 seconds in all.
const WAITS: [u64; 5] = [50, 100, 200, 400, 750];

/// Another program may let go of the file soon.
fn may_pass(e: &io::Error) -> bool {
    e.kind() == ErrorKind::PermissionDenied || (cfg!(windows) && matches!(e.raw_os_error(), Some(32 | 33)))
}

/// Try `op` again for a moment while another program holds the file.
pub fn retry<T>(mut op: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    for wait in WAITS {
        match op() {
            Err(e) if may_pass(&e) => std::thread::sleep(Duration::from_millis(wait)),
            done => return done,
        }
    }
    op()
}

#[cfg_attr(not(windows), allow(unused_variables))]
fn make_writable(path: &Path) {
    // Elsewhere the folder decides, not the file.
    #[cfg(windows)]
    if let Ok(meta) = std::fs::metadata(path) {
        let mut p = meta.permissions();
        if p.readonly() {
            p.set_readonly(false);
            let _ = std::fs::set_permissions(path, p);
        }
    }
}

/// Put `from` in the place of `to` in one step.
pub fn replace(from: &Path, to: &Path) -> io::Result<()> {
    make_writable(to);
    retry(|| std::fs::rename(from, to))
}

pub fn remove(path: &Path) -> io::Result<()> {
    make_writable(path);
    retry(|| std::fs::remove_file(path))
}

/// Delete the folders that removing `file` left empty, up to but not including `root`.
pub fn remove_empty_folders(file: &Path, root: &Path) {
    let mut dir = file.parent();
    while let Some(d) = dir.filter(|d| *d != root && d.starts_with(root)) {
        if std::fs::remove_dir(d).is_err() {
            return;
        }
        dir = d.parent();
    }
}

#[cfg(test)]
#[path = "files_tests.rs"]
mod tests;
