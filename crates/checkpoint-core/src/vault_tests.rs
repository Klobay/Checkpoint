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
        while_playing: false,
    }
}

const KEY: &str = "Hollow Knight";

fn backup_in(vault: &Vault, dir: &Path, content: &str, slot: Option<&str>) -> BackupEntry {
    backup_kind(vault, dir, content, slot, BackupKind::Manual)
}

fn backup_kind(vault: &Vault, dir: &Path, content: &str, slot: Option<&str>, kind: BackupKind) -> BackupEntry {
    let s = saves(dir, content);
    let mut r = req(&s, kind, None);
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
        ids.push(vault.backup(req(&s, BackupKind::Scheduled, None), &mut |_, _| {}).unwrap().id);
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
    let imported = vault.import(&e.path, None).unwrap();
    assert_eq!(imported.kind, BackupKind::Imported);
    assert!(imported.path.starts_with(dir.path().join("Vault")));
    // Importing the same archive again does not duplicate it.
    assert_eq!(vault.import(&e.path, None).unwrap().id, imported.id);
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
        backup_kind(&vault, dir.path(), &format!("m{i}"), None, BackupKind::Scheduled);
    }
    let mid = vault.create_slot(KEY, "Mid").unwrap();
    for i in 0..2 {
        backup_kind(&vault, dir.path(), &format!("d{i}"), Some(&mid.id), BackupKind::Scheduled);
    }
    assert_eq!(vault.apply_retention(KEY, 1).unwrap().len(), 3);
    let left = vault.list().unwrap();
    assert_eq!(left.iter().filter(|e| e.slot == MAIN_SLOT).count(), 1);
    assert_eq!(left.iter().filter(|e| e.slot == mid.id).count(), 1);
}

// ---------- Storage: each file kept once, thinning, cleanup ----------

fn object_files(vault: &Vault) -> Vec<std::path::PathBuf> {
    let mut out = vec![];
    for d in fs::read_dir(vault.root.join("objects")).into_iter().flatten().flatten() {
        if d.path().is_dir() {
            out.extend(fs::read_dir(d.path()).unwrap().flatten().map(|e| e.path()));
        }
    }
    out
}

/// Make every object look untouched for two hours, so cleanup may remove it.
fn age_objects(vault: &Vault) {
    let old = filetime::FileTime::from_unix_time(Utc::now().timestamp() - 7200, 0);
    for p in object_files(vault) {
        filetime::set_file_mtime(p, old).unwrap();
    }
}

fn restores(e: &BackupEntry) -> bool {
    crate::archive::ArchiveReader::open(&e.path).and_then(|mut r| r.verify()).is_ok()
}

#[test]
fn unchanged_files_are_kept_once() {
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::open(&dir.path().join("Vault")).unwrap();
    let a = backup_in(&vault, dir.path(), "same save", None);
    let b = backup_in(&vault, dir.path(), "same save", None);
    assert_eq!(object_files(&vault).len(), 1);
    assert!(crate::archive::ArchiveReader::open(&a.path).unwrap().is_stored());
    assert!(restores(&a) && restores(&b));
    backup_in(&vault, dir.path(), "changed save", None);
    assert_eq!(object_files(&vault).len(), 2);
}

#[test]
fn deleting_a_version_keeps_files_other_versions_use() {
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::open(&dir.path().join("Vault")).unwrap();
    let a = backup_in(&vault, dir.path(), "shared", None);
    let b = backup_in(&vault, dir.path(), "shared", None);
    let c = backup_in(&vault, dir.path(), "only in c", None);
    age_objects(&vault);
    vault.delete(&a.id).unwrap();
    assert!(restores(&b));
    vault.delete(&c.id).unwrap();
    assert_eq!(object_files(&vault).len(), 1, "c's own file is gone, the shared one stays");
    assert!(restores(&b));
}

#[test]
fn usage_counts_versions_and_objects() {
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::open(&dir.path().join("Vault")).unwrap();
    let e = backup_in(&vault, dir.path(), "some bytes", None);
    let objects: u64 = object_files(&vault).iter().map(|p| fs::metadata(p).unwrap().len()).sum();
    assert_eq!(vault.usage().unwrap(), fs::metadata(&e.path).unwrap().len() + objects);
    let report = vault.storage().unwrap();
    assert_eq!(report.len(), 1);
    assert_eq!(report[0].game_key, KEY);
    assert_eq!(report[0].versions, 1);
    assert_eq!(report[0].bytes, vault.usage().unwrap());
}

#[test]
fn cleanup_is_skipped_when_a_version_cant_be_read() {
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::open(&dir.path().join("Vault")).unwrap();
    let a = backup_in(&vault, dir.path(), "x", None);
    fs::write(vault.root.join("hollow-knight/broken.checkpoint"), b"not a zip").unwrap();
    age_objects(&vault);
    vault.delete(&a.id).unwrap();
    assert_eq!(object_files(&vault).len(), 1, "can't tell what the broken file needs, so nothing is removed");
}

#[test]
fn compact_converts_full_archives_and_they_still_restore() {
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::open(&dir.path().join("Vault")).unwrap();
    let s = saves(dir.path(), "old style");
    let path = vault.root.join("hollow-knight/20260101-000000-abcdefgh.checkpoint");
    crate::archive::write_archive(
        &path,
        crate::archive::ArchiveMeta {
            game: req(&s, BackupKind::Manual, None).game,
            label: Some("Old".into()),
            source: crate::archive::ArchiveSource { machine: "PC".into(), store: "steam".into() },
            registry: None,
            kind: None,
            fingerprint: None,
            slot: None,
            slot_name: None,
            while_playing: false,
        },
        &s,
        &mut |_, _| {},
    )
    .unwrap();
    let before = vault.list().unwrap();
    assert_eq!(vault.compact().unwrap(), 1);
    assert_eq!(vault.compact().unwrap(), 0);
    let after = vault.list().unwrap();
    assert_eq!(before, after, "same versions, same ids and labels");
    assert!(crate::archive::ArchiveReader::open(&path).unwrap().is_stored());
    assert!(restores(&after[0]));
}

fn entry_at(slot: &str, hours_ago: i64, now: DateTime<Utc>) -> BackupEntry {
    BackupEntry {
        id: format!("{slot}-{hours_ago}"),
        game_key: KEY.into(),
        title: KEY.into(),
        path: PathBuf::new(),
        created: now - Duration::hours(hours_ago),
        size: 1,
        file_count: 1,
        label: None,
        pinned: false,
        pinned_until: None,
        kind: BackupKind::Scheduled,
        fingerprint: String::new(),
        machine: "PC".into(),
        slot: slot.into(),
        while_playing: false,
    }
}

#[test]
fn thinning_keeps_recent_then_one_a_day() {
    let now = Utc::now();
    // Newest first, as the vault lists them.
    let hours = [1, 2, 3, 5, 30, 31, 50, 26 * 24, 8 * 24, 9 * 24, 10 * 24, 16 * 24, 40 * 24];
    let mut entries: Vec<BackupEntry> = hours.iter().map(|h| entry_at("main", *h, now)).collect();
    entries.sort_by(|a, b| b.created.cmp(&a.created));
    let dropped = thin(&entries, 2, now);
    let kept: Vec<&str> = entries.iter().map(|e| e.id.as_str()).filter(|id| !dropped.iter().any(|d| d == id)).collect();
    assert_eq!(
        kept,
        vec![
            "main-1", // newest two always stay
            "main-2", "main-30", // one for yesterday (newest of 30 and 31)
            "main-50", // one for the day before; nothing older than a week
        ]
    );
}

#[test]
fn thinning_never_drops_manual_or_imported() {
    let now = Utc::now();
    let entries: Vec<BackupEntry> = [1, 2, 3, 40 * 24]
        .iter()
        .enumerate()
        .map(|(i, h)| {
            let mut e = entry_at("main", *h, now);
            e.kind = if i % 2 == 0 { BackupKind::Manual } else { BackupKind::Imported };
            e
        })
        .collect();
    assert!(thin(&entries, 1, now).is_empty());
}

#[test]
fn thinning_keeps_newest_of_each_save() {
    let now = Utc::now();
    let entries = vec![entry_at("main", 1, now), entry_at("other", 2, now), entry_at("main", 3 * 24 * 10, now)];
    assert_eq!(thin(&entries, 0, now), vec!["main-720".to_string()]);
}

#[test]
fn thinning_counts_expired_safety_copies_as_automatic() {
    let now = Utc::now();
    let mut old_safety = entry_at("main", 40 * 24, now);
    old_safety.kind = BackupKind::Safety;
    old_safety.pinned_until = Some(now - Duration::days(10));
    let entries = vec![entry_at("main", 1, now), old_safety];
    assert_eq!(thin(&entries, 1, now), vec!["main-960".to_string()]);
}

#[test]
fn retention_skips_when_newest_is_damaged() {
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::open(&dir.path().join("Vault")).unwrap();
    for i in 0..3 {
        backup_kind(&vault, dir.path(), &format!("v{i}"), None, BackupKind::Scheduled);
    }
    // Damage the newest version's stored file.
    let newest = &vault.list().unwrap()[0];
    let reader = crate::archive::ArchiveReader::open(&newest.path).unwrap();
    let sha = reader.manifest.files[0].sha256.to_lowercase();
    let object = object_files(&vault).into_iter().find(|p| p.file_name().unwrap().to_string_lossy() == sha).unwrap();
    fs::write(object, b"garbage").unwrap();
    assert!(vault.apply_retention(KEY, 1).is_err());
    assert_eq!(vault.list().unwrap().len(), 3, "nothing removed while the newest can't be read back");
}
#[test]
fn thinning_leaves_protected_versions_and_counts_each_save_apart() {
    let now = Utc::now();
    let mut pinned = entry_at("main", 100 * 24, now);
    pinned.pinned = true;
    let entries = vec![entry_at("main", 1, now), entry_at("other", 2, now), entry_at("main", 3, now), pinned];
    assert_eq!(thin(&entries, 1, now), vec!["main-3".to_string()]);
}

#[test]
fn two_openings_of_one_folder_never_lose_edits() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("Vault");
    let vault = Vault::open(&root).unwrap();
    let ids: Vec<String> = (0..8).map(|i| backup_in(&vault, dir.path(), &format!("v{i}"), None).id).collect();
    let slots: Vec<Slot> = (0..8).map(|i| vault.create_slot(KEY, &format!("Save {i}")).unwrap()).collect();
    std::thread::scope(|s| {
        for i in 0..8 {
            let (root, id, slot) = (&root, &ids[i], &slots[i].id);
            s.spawn(move || Vault::open(root).unwrap().set_label(id, Some(format!("Label {i}"))).unwrap());
            s.spawn(move || Vault::open(root).unwrap().set_pinned(id, true).unwrap());
            s.spawn(move || Vault::open(root).unwrap().rename_slot(KEY, slot, &format!("Renamed {i}")).unwrap());
            s.spawn(move || Vault::open(root).unwrap().create_slot(KEY, &format!("Extra {i}")).unwrap());
            s.spawn(move || Vault::open(root).unwrap().record_session(KEY, Utc::now(), Utc::now()).unwrap());
        }
    });
    let list = vault.list().unwrap();
    let state = vault.slots(KEY).unwrap();
    assert_eq!(state.slots.len(), 17);
    for i in 0..8 {
        let e = list.iter().find(|e| e.id == ids[i]).unwrap();
        assert_eq!((e.label.clone(), e.pinned), (Some(format!("Label {i}")), true));
        assert_eq!(state.slots.iter().find(|s| s.id == slots[i].id).unwrap().name, format!("Renamed {i}"));
    }
}

#[test]
fn names_and_marks_survive_when_their_files_cannot_be_read() {
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::open(&dir.path().join("Vault")).unwrap();
    backup_in(&vault, dir.path(), "one", None);
    // A folder in the file's place reads as an error, like a file another program holds.
    for file in ["index.json", "slots.json"] {
        let p = vault.root.join(file);
        let _ = fs::remove_file(&p);
        fs::create_dir(&p).unwrap();
        assert!(vault.create_slot(KEY, "New").is_err(), "{file}");
        assert!(p.is_dir(), "{file} was replaced");
        fs::remove_dir(&p).unwrap();
    }
}

fn playing_at(minutes_ago: i64, now: DateTime<Utc>) -> BackupEntry {
    let mut e = entry_at("main", 0, now);
    e.id = format!("playing-{minutes_ago}");
    e.created = now - Duration::minutes(minutes_ago);
    e.while_playing = true;
    e
}

#[test]
fn thinning_counts_backups_made_while_playing_apart() {
    let now = Utc::now();
    let mut entries: Vec<BackupEntry> = (1..=10).map(|i| playing_at(i * 15, now)).collect();
    entries.extend((3..8).map(|h| entry_at("main", h, now)));
    entries.sort_by(|a, b| b.created.cmp(&a.created));
    let dropped = thin(&entries, 5, now);
    assert_eq!(dropped, ["playing-75", "playing-90", "playing-105", "playing-120", "playing-135", "playing-150"]);

    let mut kept = playing_at(500, now);
    kept.pinned = true;
    entries.push(kept);
    assert!(!thin(&entries, 5, now).contains(&"playing-500".to_string()));
    assert!(thin(&[playing_at(9000, now)], 0, now).is_empty(), "the newest backup of a save stays");
}

#[test]
fn index_from_0_8_loads_without_the_flag() {
    let mut v = serde_json::to_value(entry_at("main", 1, Utc::now())).unwrap();
    v.as_object_mut().unwrap().remove("whilePlaying").unwrap();
    assert!(!serde_json::from_value::<BackupEntry>(v).unwrap().while_playing);
}

#[test]
fn backup_is_dropped_when_files_change_during_it() {
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::open(&dir.path().join("Vault")).unwrap();
    let file = dir.path().join("saves/Game/slot.sav");
    let s = saves(dir.path(), "one");
    let again = || {
        let mut s = SaveSet::default();
        s.add_dir("<winAppData>/Game", &dir.path().join("saves/Game"));
        s
    };
    let r = BackupRequest { while_playing: true, ..req(&s, BackupKind::Scheduled, None) };
    let changed = vault.backup_steady(r, &again, &mut |_, _| fs::write(&file, "two").unwrap()).unwrap();
    assert!(changed.is_none());
    assert!(vault.list().unwrap().is_empty());

    let s = again();
    let r = BackupRequest { while_playing: true, ..req(&s, BackupKind::Scheduled, None) };
    let e = vault.backup_steady(r, &again, &mut |_, _| {}).unwrap().unwrap();
    assert!(e.while_playing);
    // Also after the list is rebuilt from the backup files.
    fs::remove_file(vault.root.join("index.json")).unwrap();
    assert!(vault.list().unwrap()[0].while_playing);
}

#[test]
fn what_a_session_ended_with_counts_as_a_normal_backup() {
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::open(&dir.path().join("Vault")).unwrap();
    for text in ["one", "two"] {
        let s = saves(dir.path(), text);
        vault.backup(BackupRequest { while_playing: true, ..req(&s, BackupKind::Scheduled, None) }, &mut |_, _| {}).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    vault.keep_last_of_session(KEY).unwrap();
    let flags: Vec<bool> = vault.list().unwrap().iter().map(|e| e.while_playing).collect();
    assert_eq!(flags, [false, true]);
}

/// "Kept forever" and labels live only in the index: a damaged one must not lose them,
/// or thinning would delete backups the user asked to keep.
#[test]
fn a_damaged_index_or_save_list_falls_back_to_its_previous_version() {
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::open(&dir.path().join("Vault")).unwrap();
    let e = backup_kind(&vault, dir.path(), "one", None, BackupKind::Scheduled);
    vault.set_pinned(&e.id, true).unwrap();
    vault.set_label(&e.id, Some("Before the boss".into())).unwrap();
    vault.rename_slot(KEY, MAIN_SLOT, "Endgame").unwrap();
    let mid = vault.create_slot(KEY, "Mid-game").unwrap();
    // One more change to each, so the previous version is the one with everything above.
    backup_kind(&vault, dir.path(), "two", None, BackupKind::Scheduled);
    vault.set_review(KEY, false).unwrap();

    fs::write(vault.root.join("index.json"), b"{ \"version\": 1, \"entr").unwrap();
    fs::write(vault.root.join("slots.json"), b"").unwrap();
    let list = vault.list().unwrap();
    assert_eq!(list.len(), 2, "backups made since are found on disk");
    let old = list.iter().find(|x| x.path == e.path).unwrap();
    assert!(old.pinned);
    assert_eq!(old.label.as_deref(), Some("Before the boss"));
    let state = vault.slots(KEY).unwrap();
    assert!(state.slots.iter().any(|s| s.id == mid.id && s.name == "Mid-game"));
    assert!(state.slots.iter().any(|s| s.name == "Endgame"));
}

#[test]
fn two_saves_of_a_game_cant_share_a_name() {
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::open(&dir.path().join("Vault")).unwrap();
    backup_in(&vault, dir.path(), "one", None);
    let mid = vault.create_slot(KEY, "Mid-game").unwrap();
    let err = vault.create_slot(KEY, " mid-GAME ").unwrap_err().to_string();
    assert!(err.contains("already"), "{err}");
    assert!(vault.rename_slot(KEY, MAIN_SLOT, "Mid-game").is_err());
    // Changing only the letter case of its own name is fine.
    vault.rename_slot(KEY, &mid.id, "MID-game").unwrap();
    assert_eq!(vault.slots(KEY).unwrap().slots.len(), 2);
}

/// "Add save" from a backup file that is also one of the game's backups: the save it
/// came from keeps its own.
#[test]
fn a_save_added_from_a_backup_file_never_takes_another_saves_backup() {
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::open(&dir.path().join("Vault")).unwrap();
    let e = backup_in(&vault, dir.path(), "one", None);
    let file = dir.path().join("copy.checkpoint");
    archive::write_standalone(&e.path, &file).unwrap();
    let slot = vault.create_slot(KEY, "From a file").unwrap();
    let added = vault.import_as(&file, &e_game(), &slot.id).unwrap();
    assert_ne!(added.id, e.id);
    assert_eq!(vault.latest_in_slot(KEY, MAIN_SLOT).unwrap().unwrap().id, e.id);
    assert_eq!(vault.latest_in_slot(KEY, &slot.id).unwrap().unwrap().id, added.id);
    assert!(restores(&added));
    // It still belongs to that save when the list is made anew from the files.
    for f in ["index.json", "index.json.previous"] {
        let _ = fs::remove_file(vault.root.join(f));
    }
    assert_eq!(vault.list().unwrap().iter().filter(|x| x.slot == slot.id).count(), 1);
    vault.delete_slot(KEY, &slot.id).unwrap();
    assert!(vault.latest_in_slot(KEY, MAIN_SLOT).unwrap().is_some());
}

fn e_game() -> ArchiveGame {
    ArchiveGame { key: KEY.into(), title: KEY.into(), steam: Some(367520), gog: None }
}

/// The game is known by another key here (added by hand on the other PC): its backup is
/// kept with this PC's game.
#[test]
fn a_backup_from_another_pc_is_filed_under_the_game_it_matched() {
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::open(&dir.path().join("Vault")).unwrap();
    let other = Vault::open(&dir.path().join("Other")).unwrap();
    let s = saves(dir.path(), "theirs");
    let mut r = req(&s, BackupKind::Manual, None);
    r.game = ArchiveGame { key: "custom:hollow-knight".into(), title: "hollow knight".into(), steam: None, gog: None };
    let e = other.backup(r, &mut |_, _| {}).unwrap();
    let file = dir.path().join("theirs.checkpoint");
    archive::write_standalone(&e.path, &file).unwrap();
    let kept = vault.import(&file, Some(&e_game())).unwrap();
    assert_eq!(kept.game_key, KEY);
    // The same file again is not a second backup.
    assert_eq!(vault.import(&file, Some(&e_game())).unwrap().id, kept.id);
    assert_eq!(vault.list().unwrap().len(), 1);
}

#[test]
fn the_only_backup_of_a_save_not_being_played_cant_be_deleted_on_its_own() {
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::open(&dir.path().join("Vault")).unwrap();
    let main = backup_in(&vault, dir.path(), "one", None);
    let mid = vault.create_slot(KEY, "Mid-game").unwrap();
    let a = backup_in(&vault, dir.path(), "two", Some(&mid.id));
    let err = vault.delete(&a.id).unwrap_err().to_string();
    assert!(err.contains("Mid-game"), "{err}");
    let b = backup_in(&vault, dir.path(), "three", Some(&mid.id));
    vault.delete(&a.id).unwrap();
    assert!(vault.delete(&b.id).is_err());
    // The save being played still has its files in the game's folder.
    vault.delete(&main.id).unwrap();
}

/// Files that change while they are read are read again, so a backup is never half of one
/// save and half of the next.
#[test]
fn backup_waits_until_the_files_hold_still() {
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::open(&dir.path().join("Vault")).unwrap();
    let path = dir.path().join("saves/Game/slot.sav");
    saves(dir.path(), "half");
    let reads = std::cell::Cell::new(0);
    let read = || {
        // The game writes the rest while the first try runs.
        reads.set(reads.get() + 1);
        if reads.get() == 2 {
            fs::write(&path, "half and the rest").unwrap();
        }
        let mut s = SaveSet::default();
        s.add_dir("<winAppData>/Game", &dir.path().join("saves/Game"));
        s
    };
    let calm = Calm { tries: 4, pause: std::time::Duration::from_millis(1) };
    let (e, set) = vault.backup_calm(&|s| req(s, BackupKind::Manual, None), &read, calm, &mut |_, _| {}).unwrap();
    assert_eq!(e.size, "half and the rest".len() as u64);
    assert_eq!(e.fingerprint, fingerprint(&set));
    assert_eq!(vault.list().unwrap().len(), 1, "the half one is gone");
}

/// A file another program holds for a moment (a launcher syncing) is tried again.
#[test]
fn backup_tries_again_when_a_file_cant_be_read_yet() {
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::open(&dir.path().join("Vault")).unwrap();
    let good = saves(dir.path(), "here");
    let reads = std::cell::Cell::new(0);
    let read = || {
        reads.set(reads.get() + 1);
        let mut s = good.clone();
        if reads.get() == 1 {
            s.files[0].abs = dir.path().join("not there yet");
        }
        s
    };
    let calm = Calm { tries: 3, pause: std::time::Duration::from_millis(1) };
    assert!(vault.backup_calm(&|s| req(s, BackupKind::Manual, None), &read, calm, &mut |_, _| {}).is_ok());
    let never = || {
        let mut s = good.clone();
        s.files[0].abs = dir.path().join("never there");
        s
    };
    assert!(vault.backup_calm(&|s| req(s, BackupKind::Manual, None), &never, calm, &mut |_, _| {}).is_err());
}

/// Reading back every backup finds the damaged one, and the second place mends it.
#[test]
fn a_check_finds_damaged_backups_and_mends_them_from_the_second_place() {
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::open(&dir.path().join("Vault")).unwrap();
    backup_in(&vault, dir.path(), "one", None);
    let bad = backup_in(&vault, dir.path(), "two", None);
    let second = dir.path().join("Second");
    crate::second_place::sync(&vault, &second, 10, &mut |_, _| true).unwrap();
    let hash = ArchiveReader::open(&bad.path).unwrap().manifest.files[0].sha256.clone();
    let object = vault.objects().path(&hash);
    fs::write(&object, b"rubbish").unwrap();

    let alone = vault.check(None, &mut |_, _| {}).unwrap();
    assert_eq!((alone.checked, alone.mended), (2, 0));
    assert_eq!(alone.damaged.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), [bad.id.as_str()]);

    let there = Vault::open(&second).unwrap();
    let mended = vault.check(Some(&there), &mut |_, _| {}).unwrap();
    assert_eq!((mended.checked, mended.mended), (2, 1));
    assert!(mended.damaged.is_empty());
    assert!(restores(&bad));
}

#[test]
fn a_big_backups_folder_lists_quickly() {
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::open(&dir.path().join("Vault")).unwrap();
    let e = backup_in(&vault, dir.path(), "one", None);
    let folder = e.path.parent().unwrap().to_path_buf();
    let now = Utc::now();
    let mut idx = Index { version: 1, entries: vec![] };
    for i in 0..3000 {
        let path = folder.join(format!("{i:05}.checkpoint"));
        fs::write(&path, b"").unwrap();
        idx.entries.push(BackupEntry { id: i.to_string(), path, created: now, ..e.clone() });
    }
    vault.save_index(&idx).unwrap();
    let start = std::time::Instant::now();
    assert_eq!(vault.list().unwrap().len(), 3001);
    assert!(start.elapsed() < std::time::Duration::from_millis(700), "took {:?}", start.elapsed());
}
