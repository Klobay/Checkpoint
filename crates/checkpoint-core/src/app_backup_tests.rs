use super::*;
use crate::library::{AppStore, CustomGame, Settings};
use chrono::{Duration, TimeZone, Utc};
use std::path::PathBuf;

fn custom(key: &str, title: &str, dir: &str) -> CustomGame {
    CustomGame { key: key.into(), title: title.into(), save_dirs: vec![PathBuf::from(dir)], install_dir: None }
}

fn backup_at(secs: i64, custom_games: Vec<CustomGame>) -> AppBackup {
    AppBackup {
        format: FORMAT,
        created: Utc.timestamp_opt(1_800_000_000 + secs, 0).unwrap(),
        machine: "DESK".into(),
        settings: Settings { retention: 7, ..Settings::default() },
        custom_games,
        playtime: Default::default(),
        favorites: vec![],
        pause_games: Default::default(),
    }
}

#[test]
fn save_then_list_newest_first() {
    let dir = tempfile::tempdir().unwrap();
    save(dir.path(), &backup_at(0, vec![])).unwrap();
    let info = save(dir.path(), &backup_at(60, vec![custom("custom:a", "A", "C:/a")])).unwrap();
    assert!(info.path.starts_with(dir.path().join(DIR)));
    let all = list(dir.path());
    assert_eq!(all.len(), 2);
    assert_eq!(all[0].created, backup_at(60, vec![]).created);
    assert_eq!(all[0].custom_count, 1);
    assert_eq!(all[0].machine, "DESK");
    let back = load(&all[0].path).unwrap();
    assert_eq!(back.settings.retention, 7);
    assert_eq!(back.custom_games[0].key, "custom:a");
}

#[test]
fn same_second_saves_do_not_overwrite() {
    let dir = tempfile::tempdir().unwrap();
    save(dir.path(), &backup_at(0, vec![])).unwrap();
    save(dir.path(), &backup_at(0, vec![])).unwrap();
    assert_eq!(list(dir.path()).len(), 2);
}

#[test]
fn keeps_only_the_newest_ten() {
    let dir = tempfile::tempdir().unwrap();
    for i in 0..12 {
        save(dir.path(), &backup_at(i * 60, vec![])).unwrap();
    }
    let all = list(dir.path());
    assert_eq!(all.len(), KEEP);
    assert_eq!(all.last().unwrap().created, backup_at(2 * 60, vec![]).created);
}

#[test]
fn list_skips_files_that_are_not_settings_backups() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join(DIR)).unwrap();
    std::fs::write(dir.path().join(DIR).join("settings-junk.json"), "not json").unwrap();
    std::fs::write(dir.path().join(DIR).join("notes.txt"), "hi").unwrap();
    save(dir.path(), &backup_at(0, vec![])).unwrap();
    assert_eq!(list(dir.path()).len(), 1);
    assert!(list(tempfile::tempdir().unwrap().path()).is_empty());
}

#[test]
fn load_explains_a_damaged_file() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("settings-x.json");
    std::fs::write(&p, "{").unwrap();
    let msg = load(&p).unwrap_err().to_string();
    assert!(msg.starts_with("This settings backup is damaged"), "{msg}");
}

#[test]
fn apply_keeps_what_belongs_to_this_pc() {
    let now = Utc::now();
    let current = Settings {
        vault_dir: Some("D:/Vault".into()),
        second_dir: Some("F:/Copy".into()),
        manifest_checked: Some(now),
        manifest_etag: Some("abc".into()),
        retention: 3,
        tray: false,
        ..Settings::default()
    };
    let mut b = backup_at(0, vec![]);
    b.settings.vault_dir = Some("E:/Old".into());
    b.settings.manifest_checked = Some(now - Duration::days(30));
    b.settings.manifest_etag = Some("old".into());
    b.settings.tray = true;
    let (s, _) = apply(&current, &[], &b);
    assert_eq!(s.vault_dir, Some(PathBuf::from("D:/Vault")));
    assert_eq!(s.second_dir, Some(PathBuf::from("F:/Copy")));
    assert_eq!(s.manifest_checked, Some(now));
    assert_eq!(s.manifest_etag.as_deref(), Some("abc"));
    assert_eq!(s.retention, 7);
    assert!(s.tray);
}

#[test]
fn apply_merges_added_games_by_key_backup_wins() {
    let current = vec![custom("custom:a", "A here", "C:/a"), custom("custom:b", "B", "C:/b")];
    let b = backup_at(0, vec![custom("custom:a", "A saved", "D:/a"), custom("custom:c", "C", "C:/c")]);
    let (_, games) = apply(&Settings::default(), &current, &b);
    let keys: Vec<_> = games.iter().map(|g| g.key.as_str()).collect();
    assert_eq!(keys, ["custom:a", "custom:b", "custom:c"]);
    assert_eq!(games[0].title, "A saved");
}

#[test]
fn vault_ignores_the_settings_folder() {
    let dir = tempfile::tempdir().unwrap();
    let vault = crate::vault::Vault::open(dir.path()).unwrap();
    save(dir.path(), &backup_at(0, vec![])).unwrap();
    assert!(vault.list().unwrap().is_empty());
}

#[test]
fn load_from_vault_refuses_files_elsewhere() {
    let dir = tempfile::tempdir().unwrap();
    let info = save(dir.path(), &backup_at(0, vec![])).unwrap();
    assert!(load_from_vault(dir.path(), &info.path).is_ok());
    let outside = dir.path().join("settings-x.json");
    std::fs::copy(&info.path, &outside).unwrap();
    let msg = load_from_vault(dir.path(), &outside).unwrap_err().to_string();
    assert!(msg.contains("isn't in your backups folder"), "{msg}");
    let sneaky = dir.path().join(DIR).join("..").join("settings-x.json");
    assert!(load_from_vault(dir.path(), &sneaky).is_err());
}

#[test]
fn old_settings_backup_still_loads() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("settings-old.json");
    let mut v = serde_json::to_value(backup_at(0, vec![])).unwrap();
    for field in ["playtime", "favorites", "pauseGames"] {
        v.as_object_mut().unwrap().remove(field).unwrap();
    }
    std::fs::write(&p, serde_json::to_vec(&v).unwrap()).unwrap();
    let b = load(&p).unwrap();

    // Restoring it keeps what this PC has.
    let store = AppStore::new(dir.path().join("data"));
    let mut played = crate::playtime::Playtime::default();
    played.record("Hades", Utc::now() - Duration::hours(1), Utc::now());
    store.save_playtime(&played).unwrap();
    store.save_favorites(&["Hades".into()]).unwrap();
    restore_extras(&store, &b).unwrap();
    assert_eq!(store.load_playtime(), played);
    assert_eq!(store.load_favorites(), ["Hades"]);
}

#[test]
fn restoring_brings_playtime_favorites_and_pause_choices() {
    let dir = tempfile::tempdir().unwrap();
    let store = AppStore::new(dir.path().join("data"));
    store.save_favorites(&["Hades".into(), "Celeste".into()]).unwrap();
    store.save_pause_games(&[("Hades".to_string(), true), ("Celeste".to_string(), false)].into()).unwrap();
    let mut b = backup_at(0, vec![]);
    b.playtime.record("Portal", Utc::now() - Duration::hours(1), Utc::now());
    b.favorites = vec!["Celeste".into(), "Portal".into()];
    b.pause_games = [("Hades".to_string(), false)].into();
    restore_extras(&store, &b).unwrap();
    assert_eq!(store.load_playtime(), b.playtime);
    assert_eq!(store.load_favorites(), ["Hades", "Celeste", "Portal"]);
    assert_eq!(store.load_pause_games(), [("Hades".to_string(), false), ("Celeste".to_string(), false)].into());
}

#[test]
fn same_content_ignores_dates_and_update_markers() {
    let a = backup_at(0, vec![custom("custom:a", "A", "C:/a")]);
    let mut b = backup_at(500, a.custom_games.clone());
    b.machine = "LAPTOP".into();
    b.settings.manifest_checked = Some(Utc::now());
    b.settings.manifest_etag = Some("x".into());
    b.settings.last_seen_version = "0.9.0".into();
    assert!(same_content(&a, &b));
    b.favorites.push("Hades".into());
    assert!(!same_content(&a, &b));
}
