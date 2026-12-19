use super::*;
use crate::detect::{InstalledGame, SaveSet};
use crate::library::{ScannedGame, Store};
use std::fs;

fn dirs() -> (tempfile::TempDir, PathBuf, PathBuf, PathBuf, PathBuf) {
    let t = tempfile::tempdir().unwrap();
    let mk = |n: &str| {
        let p = t.path().join(n);
        fs::create_dir_all(&p).unwrap();
        p
    };
    let (a, b, c, d) = (mk("a"), mk("b"), mk("c"), mk("d"));
    (t, a, b, c, d)
}

#[test]
fn rejected_paths_never_come_back() {
    let (_t, a, ..) = dirs();
    let mut s = Suggestions::default();
    assert!(s.offer("g", &[a.clone()], Reason::Name));
    s.reject("g", &a);
    assert!(s.for_game("g").is_empty());
    assert!(!s.offer("g", &[a.clone()], Reason::Played));
    assert!(s.for_game("g").is_empty());
}

#[test]
fn same_folder_keeps_the_best_reason() {
    let (_t, a, ..) = dirs();
    let mut s = Suggestions::default();
    s.offer("g", &[a.clone()], Reason::Name);
    assert!(!s.offer("g", &[a.clone()], Reason::Name), "nothing new");
    assert!(s.offer("g", &[a.clone()], Reason::Steam), "a better reason is news");
    assert_eq!(s.for_game("g"), vec![(a, Reason::Steam)]);
}

#[test]
fn accept_removes_it() {
    let (_t, a, b, ..) = dirs();
    let mut s = Suggestions::default();
    s.offer("g", &[a.clone(), b.clone()], Reason::Name);
    s.accept("g", &a);
    assert_eq!(s.for_game("g"), vec![(b, Reason::Name)]);
}

#[test]
fn at_most_three_best_first() {
    let (_t, a, b, c, d) = dirs();
    let mut s = Suggestions::default();
    s.offer("g", &[a.clone(), b.clone()], Reason::Name);
    s.offer("g", &[c.clone(), d.clone()], Reason::Played);
    assert_eq!(s.for_game("g"), vec![(c, Reason::Played), (d, Reason::Played), (a, Reason::Name)]);
}

#[test]
fn missing_folders_are_dropped() {
    let (t, a, ..) = dirs();
    let mut s = Suggestions::default();
    s.offer("g", &[a.clone(), t.path().join("gone")], Reason::Name);
    assert_eq!(s.for_game("g"), vec![(a, Reason::Name)]);
}

#[test]
fn summarize_counts_files_and_size() {
    let (_t, a, ..) = dirs();
    fs::write(a.join("x.sav"), "12345").unwrap();
    fs::create_dir_all(a.join("sub")).unwrap();
    fs::write(a.join("sub/y.sav"), "123").unwrap();
    let s = summarize(&a, Reason::Played);
    assert_eq!((s.file_count, s.size, s.reason), (2, 8, Reason::Played));
    assert!(s.last_modified.is_some());
}

fn game(store: Store, roots: bool) -> ScannedGame {
    let mut saves = SaveSet::default();
    if roots {
        saves.roots.push(crate::detect::SaveRoot { template: "<home>/x".into(), path: "/x".into() });
    }
    ScannedGame {
        info: InstalledGame {
            key: "g".into(),
            title: "G".into(),
            store,
            store_id: None,
            install_dir: "/games/G".into(),
            root: "/games".into(),
            art: None,
        },
        saves,
        steam_id: None,
        custom: false,
        cloud_guesses: Vec::new(),
    }
}

#[test]
fn wanted_only_when_nothing_found() {
    assert!(wanted_for(&game(Store::Steam, false)));
    assert!(!wanted_for(&game(Store::Steam, true)));
    assert!(!wanted_for(&game(Store::SavesOnly, false)));
}

#[test]
fn survives_a_round_trip() {
    let (_t, a, b, ..) = dirs();
    let mut s = Suggestions::default();
    s.offer("g", &[a.clone()], Reason::Name);
    s.reject("g", &b);
    let back: Suggestions = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
    assert_eq!(back, s);
}
