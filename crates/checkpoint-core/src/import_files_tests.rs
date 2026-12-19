use std::fs;
use std::path::Path;

use super::*;
use crate::detect::SaveSet;

fn live_with(root: &Path, files: &[&str]) -> SaveSet {
    for f in files {
        let p = root.join(f);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, "live").unwrap();
    }
    let mut s = SaveSet::default();
    s.add_dir("<winAppData>/EldenRing", root);
    s
}

fn rels(s: &SaveSet) -> Vec<(usize, String)> {
    let mut v: Vec<(usize, String)> = s.files.iter().map(|f| (f.root, f.rel.clone())).collect();
    v.sort();
    v
}

#[test]
fn lone_file_maps_under_account_folder() {
    let dir = tempfile::tempdir().unwrap();
    let live = live_with(&dir.path().join("Roaming/EldenRing"), &["76561198/ER0000.sl2", "76561198/ER0000.sl2.bak"]);
    let pick = dir.path().join("Downloads/ER0000.sl2");
    fs::create_dir_all(pick.parent().unwrap()).unwrap();
    fs::write(&pick, "mid").unwrap();
    let s = saves_from_files(&live, &[pick.clone()]).unwrap();
    assert_eq!(rels(&s), vec![(0, "76561198/ER0000.sl2".to_string())]);
    assert_eq!(s.files[0].abs, pick);
    assert_eq!(s.files[0].size, 3);
    assert_eq!(s.roots, live.roots);
}

#[test]
fn folder_keeps_layout() {
    let dir = tempfile::tempdir().unwrap();
    let live = live_with(&dir.path().join("live"), &["slots/a.sav", "b.sav"]);
    let pick = dir.path().join("copy");
    fs::create_dir_all(pick.join("slots")).unwrap();
    fs::write(pick.join("slots/a.sav"), "1").unwrap();
    fs::write(pick.join("b.sav"), "2").unwrap();
    fs::write(pick.join("extra.sav"), "3").unwrap();
    let s = saves_from_files(&live, &[pick]).unwrap();
    assert_eq!(
        rels(&s),
        vec![(0, "b.sav".to_string()), (0, "extra.sav".to_string()), (0, "slots/a.sav".to_string())]
    );
}

#[test]
fn unrelated_files_error() {
    let dir = tempfile::tempdir().unwrap();
    let live = live_with(&dir.path().join("live"), &["76561198/ER0000.sl2"]);
    let pick = dir.path().join("notes.txt");
    fs::write(&pick, "hi").unwrap();
    let err = saves_from_files(&live, &[pick]).unwrap_err().to_string();
    assert!(err.contains("ER0000.sl2"), "{err}");
}

#[test]
fn single_root_without_files_falls_back() {
    let dir = tempfile::tempdir().unwrap();
    let mut live = SaveSet::default();
    live.roots.push(crate::detect::SaveRoot { template: "<winAppData>/Game".into(), path: dir.path().join("none") });
    let pick = dir.path().join("save1.dat");
    fs::write(&pick, "x").unwrap();
    let s = saves_from_files(&live, &[pick]).unwrap();
    assert_eq!(rels(&s), vec![(0, "save1.dat".to_string())]);
}

#[test]
fn no_known_location_errors() {
    let dir = tempfile::tempdir().unwrap();
    let pick = dir.path().join("save1.dat");
    fs::write(&pick, "x").unwrap();
    assert!(saves_from_files(&SaveSet::default(), &[pick]).is_err());
}
