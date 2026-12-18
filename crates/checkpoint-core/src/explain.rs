//! Turns low-level errors into a sentence a player can act on:
//! "<what happened>. <what to do>. Details: <raw error>".
//! The app shows the part before "Details:" and keeps the rest in Activity.

use std::io::{self, ErrorKind};

/// A plain explanation of a file error, with the raw error after "Details:".
pub fn io(e: &io::Error) -> String {
    classify(e.kind(), e.raw_os_error(), cfg!(windows), &e.to_string())
}

/// `windows`: read `raw` as a Windows error code (they differ from Linux and macOS).
pub(crate) fn classify(kind: ErrorKind, raw: Option<i32>, windows: bool, details: &str) -> String {
    let win = |codes: &[i32]| windows && raw.is_some_and(|c| codes.contains(&c));
    let what = if kind == ErrorKind::PermissionDenied || win(&[5]) {
        "Windows didn't allow Checkpoint to change a file. Close the game and any program using its saves, \
         check the folder isn't read-only, then try again"
    } else if win(&[32, 33]) {
        "Another program has the file open, such as the game or OneDrive. Close it, wait for syncing to \
         finish, then try again"
    } else if kind == ErrorKind::StorageFull || win(&[39, 112]) {
        "The drive is full. Free some space, or choose a history folder on another drive in Settings, \
         then try again"
    } else if kind == ErrorKind::NotFound || win(&[2, 3]) {
        "A file or folder Checkpoint needs isn't there anymore. Scan again; if it was on a USB or network \
         drive, connect it first"
    } else {
        "Something went wrong while reading or writing files. Try again; if it keeps happening, restart \
         your PC and check the drive"
    };
    format!("{what}. Details: {details}")
}

#[cfg(test)]
#[path = "explain_tests.rs"]
mod tests;
