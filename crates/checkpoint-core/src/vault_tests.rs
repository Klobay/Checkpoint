use std::fs;

use super::*;
use crate::archive::ArchiveGame;
use crate::detect::SaveSet;

fn saves(dir: &Path, content: &str) -> SaveSet {
    let root = dir.join("saves/Game");
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("slot.sav"), content).unwrap();
    let mut s = SaveSet::default();
    s.add_dir("<winAppData>/Game", &root);
    s
}

fn req<'a>(s: &'a SaveSet, kind: BackupKind, label: Option<&str>) -> BackupRequest<'a> {
    BackupRequest {
        game: ArchiveGame { key: "Hollow Knight".into(), title: "Hollow Knight".into(), steam: Some(367520), gog: None },
        saves: s,
        label: label.map(String::from),
        kind,
        machine: "PC".into(),
        store: "steam".into(),
        registry: None,
        slot: None,
    }
}

const KEY: &str = "Hollow Knight";

fn backup_in(vault: &Vault, dir: &Path, content: &str, slot: Option<&str>) -> BackupEntry {
    let s = saves(dir, content);
    let mut r = req(&s, BackupKind::Manual, None);
    r.slot = slot.map(String::from);
    let e = vault.backup(r, &mut |_, _| {}).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(5));
    e
}

#[test]
fn backup_creates_archive_and_index() {
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::open(&dir.path().join("Vault")).unwrap();
    let s = saves(dir.path(), "one");
    let e = vault.backup(req(&s, BackupKind::Manual, Some("First")), &mut |_, _| {}).unwrap();
    assert!(e.path.is_file());
    assert!(e.path.starts_with(dir.path().join("Vault/hollow-knight")));
    assert_eq!(e.path.extension().unwrap(), "checkpoint");
    assert_eq!(e.file_count, 1);
    assert_eq!(e.size, 3);
    assert_eq!(e.label.as_deref(), Some("First"));
    assert_eq!(e.fingerprint, fingerprint(&s));
    assert!(dir.path().join("Vault/index.json").is_file());
    let list = vault.list().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].id, e.id);
}

#[test]
fn index_rebuilt_from_archives() {
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::open(&dir.path().join("Vault")).unwrap();
    let s = saves(dir.path(), "one");
    let e = vault.backup(req(&s, BackupKind::Safety, Some("Safety copy")), &mut |_, _| {}).unwrap();
    fs::remove_file(dir.path().join("Vault/index.json")).unwrap();
    let list = Vault::open(&dir.path().join("Vault")).unwrap().list().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].path, e.path);
    assert_eq!(list[0].label.as_deref(), Some("Safety copy"));
    assert_eq!(list[0].kind, BackupKind::Safety);
    assert_eq!(list[0].fingerprint, e.fingerprint);
    // An archive removed by hand disappears from the list.
    fs::remove_file(&e.path).unwrap();
    assert!(vault.list().unwrap().is_empty());
}

#[test]
fn retention_keeps_pinned_and_latest_n() {
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::open(&dir.path().join("Vault")).unwrap();
    let mut ids = vec![];
    for i in 0..5 {
        let s = saves(dir.path(), &format!("v{i}"));
        ids.push(vault.backup(req(&s, BackupKind::Manual, None), &mut |_, _| {}).unwrap().id);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    vault.set_pinned(&ids[0], true).unwrap();
    let removed = vault.apply_retention("Hollow Knight", 2).unwrap();
    assert_eq!(removed.len(), 2);
    let left: Vec<String> = vault.list().unwrap().into_iter().map(|e| e.id).collect();
    assert!(left.contains(&ids[0]), "pinned kept");
    assert!(left.contains(&ids[4]) && left.contains(&ids[3]), "latest two kept");
    assert_eq!(left.len(), 3);
}

#[test]
fn safety_backups_are_pinned_for_30_days() {
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::open(&dir.path().join("Vault")).unwrap();
    let s = saves(dir.path(), "x");
    let e = vault.backup(req(&s, BackupKind::Safety, None), &mut |_, _| {}).unwrap();
    let until = e.pinned_until.unwrap();
    assert!(until > Utc::now() + chrono::Duration::days(29));
    assert!(e.is_protected(Utc::now()));
}

#[test]
fn vault_open_reports_missing_drive() {
    let err = Vault::open(Path::new("/definitely-not-a-drive-xyz/sub/Vault")).err().expect("must fail");
    assert!(err.to_string().contains("isn't available"), "{err}");
}

#[test]
fn backup_with_no_files_errors_without_writing() {
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::open(&dir.path().join("Vault")).unwrap();
    let empty = SaveSet::default();
    assert!(vault.backup(req(&empty, BackupKind::Manual, None), &mut |_, _| {}).is_err());
    assert!(!dir.path().join("Vault/hollow-knight").exists());
    assert!(vault.list().unwrap().is_empty());
}

#[test]
fn import_copies_archive_into_vault_and_labels_edit() {
    let dir = tempfile::tempdir().unwrap();
    let other = Vault::open(&dir.path().join("Other")).unwrap();
    let s = saves(dir.path(), "x");
    let e = other.backup(req(&s, BackupKind::Manual, None), &mut |_, _| {}).unwrap();
    let vault = Vault::open(&dir.path().join("Vault")).unwrap();
    let imported = vault.import(&e.path).unwrap();
    assert_eq!(imported.kind, BackupKind::Imported);
    assert!(imported.path.starts_with(dir.path().join("Vault")));
    // Importing the same archive again does not duplicate it.
    assert_eq!(vault.import(&e.path).unwrap().id, imported.id);
    vault.set_label(&imported.id, Some("From old PC".into())).unwrap();
    assert_eq!(vault.get(&imported.id).unwrap().label.as_deref(), Some("From old PC"));
    vault.delete(&imported.id).unwrap();
    assert!(!imported.path.exists());
}

#[test]
fn fingerprint_changes_when_file_changes() {
    let dir = tempfile::tempdir().unwrap();
    let a = saves(dir.path(), "one");
    let b = saves(dir.path(), "two!");
    assert_ne!(fingerprint(&a), fingerprint(&b));
    assert_eq!(fingerprint(&b), fingerprint(&b.clone()));
}

#[test]
fn slots_default_to_main() {
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::open(&dir.path().join("Vault")).unwrap();
    let st = vault.slots(KEY).unwrap();
    assert_eq!(st.active, MAIN_SLOT);
    assert_eq!(st.slots.len(), 1);
    assert_eq!(st.slots[0].name, "Main save");
    let e = backup_in(&vault, dir.path(), "x", None);
    assert_eq!(e.slot, MAIN_SLOT);
}

#[test]
fn backup_goes_to_active_slot() {
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::open(&dir.path().join("Vault")).unwrap();
    backup_in(&vault, dir.path(), "end", None);
    let mid = vault.create_slot(KEY, "  Mid-game ").unwrap();
    assert_eq!(mid.name, "Mid-game");
    assert_ne!(mid.id, MAIN_SLOT);
    vault.set_active(KEY, &mid.id).unwrap();
    let e = backup_in(&vault, dir.path(), "mid", None);
    assert_eq!(e.slot, mid.id);
    assert_eq!(vault.latest_in_slot(KEY, &mid.id).unwrap().unwrap().id, e.id);
    assert_eq!(vault.latest_in_slot(KEY, MAIN_SLOT).unwrap().unwrap().slot, MAIN_SLOT);
    let st = vault.slots(KEY).unwrap();
    assert_eq!(st.active, mid.id);
    assert_eq!(st.slots.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Main save", "Mid-game"]);
    // Setting an unknown slot active fails.
    assert!(vault.set_active(KEY, "nope").is_err());
}

#[test]
fn rename_and_delete_slot() {
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::open(&dir.path().join("Vault")).unwrap();
    backup_in(&vault, dir.path(), "end", None);
    let mid = vault.create_slot(KEY, "Mid").unwrap();
    let in_mid = backup_in(&vault, dir.path(), "mid", Some(&mid.id));
    vault.rename_slot(KEY, MAIN_SLOT, "Endgame").unwrap();
    assert!(vault.rename_slot(KEY, MAIN_SLOT, "   ").is_err());
    assert_eq!(vault.slots(KEY).unwrap().slots[0].name, "Endgame");
    assert!(vault.delete_slot(KEY, MAIN_SLOT).is_err(), "active slot can't be deleted");
    vault.delete_slot(KEY, &mid.id).unwrap();
    assert!(!in_mid.path.exists());
    assert_eq!(vault.slots(KEY).unwrap().slots.len(), 1);
    assert_eq!(vault.list().unwrap().len(), 1);
}

#[test]
fn assign_slot_moves_a_backup() {
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::open(&dir.path().join("Vault")).unwrap();
    let e = backup_in(&vault, dir.path(), "x", None);
    let mid = vault.create_slot(KEY, "Mid").unwrap();
    assert_eq!(vault.assign_slot(&e.id, &mid.id).unwrap().slot, mid.id);
    assert_eq!(vault.latest_in_slot(KEY, &mid.id).unwrap().unwrap().id, e.id);
    assert!(vault.latest_in_slot(KEY, MAIN_SLOT).unwrap().is_none());
}

#[test]
fn slots_rebuilt_from_archives() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("Vault");
    let vault = Vault::open(&root).unwrap();
    backup_in(&vault, dir.path(), "end", None);
    let mid = vault.create_slot(KEY, "Mid-game").unwrap();
    backup_in(&vault, dir.path(), "mid", Some(&mid.id));
    fs::remove_file(root.join("index.json")).unwrap();
    fs::remove_file(root.join("slots.json")).unwrap();
    let vault = Vault::open(&root).unwrap();
    let st = vault.slots(KEY).unwrap();
    let names: Vec<&str> = st.slots.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Main save", "Mid-game"]);
    assert_eq!(st.active, mid.id, "newest backup's slot");
}

#[test]
fn retention_is_per_slot() {
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::open(&dir.path().join("Vault")).unwrap();
    for i in 0..3 {
        backup_in(&vault, dir.path(), &format!("m{i}"), None);
    }
    let mid = vault.create_slot(KEY, "Mid").unwrap();
    for i in 0..2 {
        backup_in(&vault, dir.path(), &format!("d{i}"), Some(&mid.id));
    }
    assert_eq!(vault.apply_retention(KEY, 1).unwrap().len(), 3);
    let left = vault.list().unwrap();
    assert_eq!(left.iter().filter(|e| e.slot == MAIN_SLOT).count(), 1);
    assert_eq!(left.iter().filter(|e| e.slot == mid.id).count(), 1);
}
