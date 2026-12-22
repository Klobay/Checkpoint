use std::fs;
use std::path::Path;

use super::*;
use crate::archive::{ArchiveGame, ArchiveReader};
use crate::detect::SaveSet;
use crate::vault::{BackupKind, BackupRequest};

const KEY: &str = "Hades";

struct Place {
    dir: tempfile::TempDir,
    first: Vault,
    second: PathBuf,
}

fn place() -> Place {
    let dir = tempfile::tempdir().unwrap();
    let first = Vault::open(&dir.path().join("First")).unwrap();
    let second = dir.path().join("Second");
    Place { dir, first, second }
}

fn add(p: &Place, text: &str, kind: BackupKind, slot: Option<&str>) -> BackupEntry {
    let root = p.dir.path().join("saves");
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("a.sav"), text).unwrap();
    fs::write(root.join("same.sav"), "never changes").unwrap();
    let mut saves = SaveSet::default();
    saves.add_dir("<winAppData>/Hades", &root);
    let e = p
        .first
        .backup(
            BackupRequest {
                game: ArchiveGame { key: KEY.into(), title: KEY.into(), steam: None, gog: None },
                saves: &saves,
                label: None,
                kind,
                machine: "PC".into(),
                store: "steam".into(),
                registry: None,
                slot: slot.map(String::from),
                while_playing: false,
            },
            &mut |_, _| {},
        )
        .unwrap();
    std::thread::sleep(std::time::Duration::from_millis(5));
    e
}

fn run(p: &Place) -> SyncReport {
    sync(&p.first, &p.second, 5, &mut |_, _| true).unwrap()
}

fn text_of(e: &BackupEntry) -> String {
    let out = tempfile::tempdir().unwrap();
    let mut r = ArchiveReader::open(&e.path).unwrap();
    let f = r.manifest.files.iter().find(|f| f.path == "a.sav").unwrap().clone();
    r.extract_to(&f, &out.path().join("x")).unwrap();
    fs::read_to_string(out.path().join("x")).unwrap()
}

#[test]
fn only_folders_apart_from_each_other_are_allowed() {
    let dir = tempfile::tempdir().unwrap();
    let first = dir.path().join("Backups");
    fs::create_dir_all(first.join("inner")).unwrap();
    for bad in [first.clone(), first.join("inner"), first.join("new/deeper"), dir.path().to_path_buf(), dir.path().join("BACKUPS"), first.join("inner/..")] {
        let e = check(&first, &bad).unwrap_err().to_string();
        assert_eq!(e, "Pick a folder outside your backups folder.", "{}", bad.display());
    }
    check(&first, &dir.path().join("Backups 2")).unwrap();
    check(&first, &dir.path().join("Other/Backups")).unwrap();
}

#[test]
fn everything_arrives_and_opens_there() {
    let p = place();
    let one = add(&p, "one", BackupKind::Manual, None);
    let other = p.first.create_slot(KEY, "Second run").unwrap();
    let two = add(&p, "two", BackupKind::Scheduled, Some(&other.id));
    p.first.set_active(KEY, &other.id).unwrap();
    p.first.set_label(&one.id, Some("Before the boss".into())).unwrap();
    p.first.set_pinned(&one.id, true).unwrap();
    fs::create_dir_all(p.first.root.join("_checkpoint")).unwrap();
    fs::write(p.first.root.join("_checkpoint/settings-20261222-100000.json"), "{}").unwrap();

    assert_eq!(run(&p), SyncReport { copied: 2, failed: 0 });
    let there = Vault::open(&p.second).unwrap();
    let list = there.list().unwrap();
    assert_eq!(list.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), [two.id.as_str(), one.id.as_str()]);
    assert_eq!((list[1].label.as_deref(), list[1].pinned, list[1].kind), (Some("Before the boss"), true, BackupKind::Manual));
    assert_eq!((text_of(&list[0]), text_of(&list[1])), ("two".to_string(), "one".to_string()));
    let state = there.slots(KEY).unwrap();
    assert_eq!(state.active, other.id);
    assert_eq!(state.slots.iter().find(|s| s.id == other.id).unwrap().name, "Second run");
    assert!(p.second.join("_checkpoint/settings-20261222-100000.json").is_file());
}

#[test]
fn a_second_run_copies_nothing_but_follows_changes() {
    let p = place();
    let e = add(&p, "one", BackupKind::Manual, None);
    run(&p);
    assert_eq!(run(&p), SyncReport::default());
    assert_eq!(waiting(&p.first, &p.second, 5).unwrap(), 0);
    p.first.set_label(&e.id, Some("New label".into())).unwrap();
    p.first.rename_slot(KEY, "main", "First run").unwrap();
    assert_eq!(run(&p), SyncReport::default());
    let there = Vault::open(&p.second).unwrap();
    assert_eq!(there.list().unwrap()[0].label.as_deref(), Some("New label"));
    assert_eq!(there.slots(KEY).unwrap().slots[0].name, "First run");
    // The list there was lost: the same backups aren't copied twice.
    fs::remove_file(p.second.join("index.json")).unwrap();
    assert_eq!(run(&p), SyncReport::default());
    assert_eq!(there.list().unwrap().len(), 1);
}

#[test]
fn nothing_is_deleted_there_when_the_first_folder_is_emptied() {
    let p = place();
    for t in ["one", "two"] {
        add(&p, t, BackupKind::Manual, None);
    }
    run(&p);
    fs::remove_dir_all(&p.first.root).unwrap();
    fs::create_dir_all(&p.first.root).unwrap();
    assert_eq!(run(&p), SyncReport::default());
    let list = Vault::open(&p.second).unwrap().list().unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(text_of(&list[1]), "one");
}

#[test]
fn a_damaged_backup_does_not_stop_the_others() {
    let p = place();
    let bad = add(&p, "one", BackupKind::Manual, None);
    add(&p, "two", BackupKind::Manual, None);
    let sha = ArchiveReader::open(&bad.path).unwrap().manifest.files.iter().find(|f| f.path == "a.sav").unwrap().sha256.clone();
    fs::write(p.first.objects().path(&sha), b"garbage").unwrap();
    assert_eq!(run(&p), SyncReport { copied: 1, failed: 1 });
    let list = Vault::open(&p.second).unwrap().list().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(text_of(&list[0]), "two");
}

#[test]
fn stopping_halfway_leaves_a_folder_that_opens() {
    let p = place();
    for i in 0..4 {
        add(&p, &format!("v{i}"), BackupKind::Manual, None);
    }
    let r = sync(&p.first, &p.second, 5, &mut |done, _| done < 2).unwrap();
    assert_eq!(r.copied, 2);
    let there = Vault::open(&p.second).unwrap();
    assert_eq!(there.list().unwrap().len(), 2);
    assert_eq!(waiting(&p.first, &p.second, 5).unwrap(), 2);
    // Left over from a copy that was cut off.
    let copy = there.list().unwrap()[0].path.with_extension("checkpoint.partial");
    fs::write(copy, "half").unwrap();
    assert_eq!(run(&p).copied, 2);
    assert_eq!(there.list().unwrap().len(), 4);
}

#[test]
fn automatic_backups_are_thinned_there_too_and_not_copied_again() {
    let p = place();
    for i in 0..4 {
        add(&p, &format!("v{i}"), BackupKind::Scheduled, None);
    }
    sync(&p.first, &p.second, 4, &mut |_, _| true).unwrap();
    // The two newest are gone here; there they still count, so the older ones make room.
    for e in p.first.list().unwrap().into_iter().take(2) {
        p.first.delete(&e.id).unwrap();
    }
    let r = sync(&p.first, &p.second, 2, &mut |_, _| true).unwrap();
    assert_eq!(r.copied, 0);
    let there = Vault::open(&p.second).unwrap();
    assert_eq!(there.list().unwrap().len(), 2);
    assert_eq!(sync(&p.first, &p.second, 2, &mut |_, _| true).unwrap(), SyncReport::default());
}

#[test]
fn a_place_that_is_not_connected_is_an_error() {
    let p = place();
    add(&p, "one", BackupKind::Manual, None);
    assert!(sync(&p.first, Path::new("/nowhere/at/all"), 5, &mut |_, _| true).is_err());
}

#[test]
fn full_backups_from_older_versions_are_copied_whole() {
    let p = place();
    let e = add(&p, "one", BackupKind::Manual, None);
    let whole = p.dir.path().join("whole.checkpoint");
    crate::archive::write_standalone(&e.path, &whole).unwrap();
    fs::rename(&whole, &e.path).unwrap();
    assert_eq!(run(&p).copied, 1);
    let there = Vault::open(&p.second).unwrap().list().unwrap();
    assert_eq!(text_of(&there[0]), "one");
}
