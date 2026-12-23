use std::fs;
use std::io;

use super::*;

#[test]
fn a_file_held_for_a_moment_is_tried_again() {
    let mut n = 0;
    let out = retry(|| {
        n += 1;
        if n < 3 { Err(io::Error::from(io::ErrorKind::PermissionDenied)) } else { Ok(n) }
    });
    assert_eq!(out.unwrap(), 3);
    // Anything else is reported at once.
    let mut n = 0;
    let out: io::Result<()> = retry(|| {
        n += 1;
        Err(io::Error::from(io::ErrorKind::NotFound))
    });
    assert!(out.is_err());
    assert_eq!(n, 1);
}

#[test]
fn only_folders_left_empty_are_removed() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("saves");
    fs::create_dir_all(root.join("farm/one")).unwrap();
    fs::create_dir_all(root.join("kept/two")).unwrap();
    fs::write(root.join("kept/note"), "x").unwrap();
    remove_empty_folders(&root.join("farm/one/gone.sav"), &root);
    assert!(!root.join("farm").exists());
    remove_empty_folders(&root.join("kept/two/gone.sav"), &root);
    assert!(root.join("kept").is_dir() && !root.join("kept/two").exists());
    assert!(root.is_dir());
}
