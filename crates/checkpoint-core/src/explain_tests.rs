use std::io::{Error as IoError, ErrorKind};

use super::*;

#[test]
fn access_denied_says_close_the_game() {
    let m = io(&IoError::new(ErrorKind::PermissionDenied, "Access is denied. (os error 5)"));
    assert!(m.starts_with("Windows didn't allow Checkpoint to change a file."), "{m}");
    assert!(m.contains("Close the game"), "{m}");
    assert!(m.ends_with("Details: Access is denied. (os error 5)"), "{m}");
}

#[test]
fn file_in_use_on_windows() {
    let m = classify(ErrorKind::Other, Some(32), true, "in use (os error 32)");
    assert!(m.starts_with("Another program has the file open"), "{m}");
    assert!(m.contains("OneDrive"), "{m}");
    // Code 32 means something else off Windows.
    assert!(!classify(ErrorKind::Other, Some(32), false, "x").starts_with("Another program"));
}

#[test]
fn disk_full_and_missing() {
    let full = classify(ErrorKind::StorageFull, None, false, "No space left on device");
    assert!(full.starts_with("The drive is full."), "{full}");
    assert!(full.contains("another drive"), "{full}");
    let win_full = classify(ErrorKind::Other, Some(112), true, "x");
    assert!(win_full.starts_with("The drive is full."));
    let gone = io(&IoError::new(ErrorKind::NotFound, "The system cannot find the path specified. (os error 3)"));
    assert!(gone.starts_with("A file or folder Checkpoint needs isn't there anymore."), "{gone}");
    assert!(gone.contains("Scan again"), "{gone}");
}

#[test]
fn unknown_still_has_a_next_step() {
    let m = classify(ErrorKind::Other, None, false, "weird");
    assert!(m.starts_with("Something went wrong while reading or writing files."), "{m}");
    assert!(m.ends_with("Details: weird"));
}

#[test]
fn error_display_is_plain() {
    let e: crate::Error = IoError::new(ErrorKind::PermissionDenied, "denied").into();
    assert!(e.to_string().starts_with("Windows didn't allow"));
    let z: crate::Error = zip::result::ZipError::InvalidArchive("bad".into()).into();
    assert!(z.to_string().starts_with("This backup file is damaged or isn't a Checkpoint backup."), "{z}");
}
