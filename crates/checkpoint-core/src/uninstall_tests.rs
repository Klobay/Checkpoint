use std::fs;

use super::*;

fn names(paths: Vec<PathBuf>) -> Vec<String> {
    let mut n: Vec<String> = paths.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
    n.sort();
    n
}

#[test]
fn everything_but_backups_is_removable() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("app.checkpoint.desktop");
    for d in ["art", "Checkpoint/Vault/hades", "copies"] {
        fs::create_dir_all(data.join(d)).unwrap();
    }
    fs::write(data.join("settings.json"), "{}").unwrap();
    let elsewhere = dir.path().join("Documents/Vault");
    assert_eq!(names(removable(&data, &[elsewhere.clone()])), ["Checkpoint", "art", "copies", "settings.json"]);
    // The backups folder is deeper inside; the second place is one of the folders itself.
    assert_eq!(names(removable(&data, &[data.join("Checkpoint/Vault"), data.join("copies")])), ["art", "settings.json"]);
}

#[test]
fn nothing_is_removable_when_the_data_is_inside_a_backups_folder() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    fs::create_dir_all(&data).unwrap();
    fs::write(data.join("settings.json"), "{}").unwrap();
    assert!(removable(&data, &[dir.path().to_path_buf()]).is_empty());
    assert!(removable(&data, &[data.clone()]).is_empty());
    assert!(removable(&dir.path().join("missing"), &[]).is_empty());
}

#[test]
fn a_folder_with_backups_stays_even_when_no_setting_names_it() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    fs::create_dir_all(data.join("old place/hades")).unwrap();
    fs::write(data.join("old place/hades/2026-12-01.CHECKPOINT"), "x").unwrap();
    fs::write(data.join("one.checkpoint"), "x").unwrap();
    fs::write(data.join("settings.json"), "{}").unwrap();
    assert_eq!(names(removable(&data, &[])), ["settings.json"]);
}
