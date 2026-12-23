use std::fs;

use super::*;
use crate::archive::ArchiveGame;
use crate::manifest::{Manifest, ManifestIndex};
use crate::paths::PathContext;
use crate::platform::FakePlatform;
use crate::vault::{BackupKind, BackupRequest, Vault, MAIN_SLOT};

const YAML: &str = r#"
Old Game:
  files:
    "<winAppData>/OldStudio/Old Game/save.sav":
      tags: [save]
  installDir:
    Old Game: {}
"#;

fn setup() -> (tempfile::TempDir, FakePlatform, Manifest) {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("Users/Ana");
    fs::create_dir_all(home.join("AppData/Roaming/OldStudio/Old Game")).unwrap();
    fs::write(home.join("AppData/Roaming/OldStudio/Old Game/save.sav"), "v1").unwrap();
    let mut p = FakePlatform::default();
    p.ctx = PathContext {
        app_data: Some(home.join("AppData/Roaming")),
        documents: Some(home.join("Documents")),
        home: Some(home),
        ..Default::default()
    };
    (dir, p, Manifest::from_ludusavi_yaml(YAML).unwrap())
}

fn backup(vault: &Vault, g: &ScannedGame) {
    vault
        .backup(
            BackupRequest {
                game: ArchiveGame { key: g.info.key.clone(), title: g.info.title.clone(), steam: None, gog: None },
                saves: &g.saves,
                label: None,
                kind: BackupKind::Manual,
                machine: "PC".into(),
                store: "x".into(),
                registry: None,
                slot: None,
                while_playing: false,
            },
            &mut |_, _| {},
        )
        .unwrap();
}

#[test]
fn status_changed_when_fingerprint_differs() {
    let (dir, p, m) = setup();
    let idx = ManifestIndex::new(&m);
    let vault = Vault::open(&dir.path().join("Vault")).unwrap();
    let scanned = scan(&p, &m, &idx, &Settings::default(), &[], &mut |_| {});
    assert_eq!(scanned.len(), 1);
    assert_eq!(scanned[0].info.store, Store::SavesOnly);
    let views = build_views(&scanned, &vault.list().unwrap(), &HashMap::new());
    assert_eq!(views[0].status, GameStatus::NeverBackedUp);
    assert!(!views[0].installed);

    backup(&vault, &scanned[0]);
    let views = build_views(&scanned, &vault.list().unwrap(), &HashMap::new());
    assert_eq!(views[0].status, GameStatus::Protected);
    assert_eq!(views[0].backup_count, 1);
    assert!(views[0].last_backup.is_some());

    let f = p.ctx.app_data.clone().unwrap().join("OldStudio/Old Game/save.sav");
    fs::write(&f, "v2 changed").unwrap();
    let rescanned = scan(&p, &m, &idx, &Settings::default(), &[], &mut |_| {});
    let views = build_views(&rescanned, &vault.list().unwrap(), &HashMap::new());
    assert_eq!(views[0].status, GameStatus::Changed);
}

#[test]
fn custom_game_templatized_and_included() {
    let (dir, p, m) = setup();
    let idx = ManifestIndex::new(&m);
    let docs = p.ctx.documents.clone().unwrap();
    fs::create_dir_all(docs.join("My Mod Game/Saves")).unwrap();
    fs::write(docs.join("My Mod Game/Saves/a.sav"), "a").unwrap();
    let custom = vec![CustomGame {
        key: "custom:my-mod-game".into(),
        title: "My Mod Game".into(),
        save_dirs: vec![docs.join("My Mod Game/Saves")],
        install_dir: None,
    }];
    let scanned = scan(&p, &m, &idx, &Settings::default(), &custom, &mut |_| {});
    let g = scanned.iter().find(|g| g.info.key == "custom:my-mod-game").unwrap();
    assert_eq!(g.info.store, Store::Manual);
    assert_eq!(g.saves.roots[0].template, "<winDocuments>/My Mod Game/Saves");
    assert_eq!(g.saves.files.len(), 1);
    let vault = Vault::open(&dir.path().join("Vault")).unwrap();
    let views = build_views(&scanned, &vault.list().unwrap(), &HashMap::new());
    let v = views.iter().find(|v| v.key == "custom:my-mod-game").unwrap();
    assert!(v.custom);
    assert_eq!(v.roots[0].template, "<winDocuments>/My Mod Game/Saves");
}

#[test]
fn vault_only_game_shown_as_restorable() {
    let (dir, p, m) = setup();
    let idx = ManifestIndex::new(&m);
    let vault = Vault::open(&dir.path().join("Vault")).unwrap();
    let scanned = scan(&p, &m, &idx, &Settings::default(), &[], &mut |_| {});
    backup(&vault, &scanned[0]);
    // Saves disappear (new PC): the game stays visible from its backups.
    fs::remove_dir_all(p.ctx.app_data.clone().unwrap().join("OldStudio")).unwrap();
    let rescanned = scan(&p, &m, &idx, &Settings::default(), &[], &mut |_| {});
    assert!(rescanned.is_empty());
    let views = build_views(&rescanned, &vault.list().unwrap(), &HashMap::new());
    assert_eq!(views.len(), 1);
    assert_eq!(views[0].status, GameStatus::Restorable);
    assert_eq!(views[0].title, "Old Game");
}

#[test]
fn store_persists_settings_custom_games_and_activity() {
    let dir = tempfile::tempdir().unwrap();
    let store = AppStore::new(dir.path().to_path_buf());
    let s = store.load_settings();
    assert_eq!(s.schedule_hours, Some(6));
    assert_eq!(s.retention, 5);
    assert!(s.download_art);
    let mut s2 = s.clone();
    s2.retention = 3;
    store.save_settings(&s2).unwrap();
    assert_eq!(store.load_settings().retention, 3);

    store.save_custom(&[CustomGame { key: "custom:x".into(), title: "X".into(), save_dirs: vec![], install_dir: None }]).unwrap();
    assert_eq!(store.load_custom().len(), 1);

    for i in 0..(ACTIVITY_CAP + 5) {
        store.push_activity(ActivityKind::Backup, &format!("t{i}"), "d", true).unwrap();
    }
    let a = store.activity();
    assert_eq!(a.len(), ACTIVITY_CAP);
    assert_eq!(a[0].title, format!("t{}", ACTIVITY_CAP + 4), "newest first");
}

#[test]
fn status_uses_active_slot() {
    let (dir, p, m) = setup();
    let idx = ManifestIndex::new(&m);
    let vault = Vault::open(&dir.path().join("Vault")).unwrap();
    let scanned = scan(&p, &m, &idx, &Settings::default(), &[], &mut |_| {});
    let key = scanned[0].info.key.clone();
    backup(&vault, &scanned[0]);
    // Mid-game holds different files.
    let other = dir.path().join("elsewhere");
    fs::create_dir_all(&other).unwrap();
    fs::write(other.join("save.sav"), "mid-game").unwrap();
    let mut mid_saves = crate::detect::SaveSet::default();
    mid_saves.add_dir(&scanned[0].saves.roots[0].template, &other);
    let mid = vault.create_slot(&key, "Mid-game").unwrap();
    vault
        .backup(
            BackupRequest {
                game: ArchiveGame { key: key.clone(), title: "Old Game".into(), steam: None, gog: None },
                saves: &mid_saves,
                label: None,
                kind: BackupKind::Manual,
                machine: "PC".into(),
                store: "x".into(),
                registry: None,
                slot: Some(mid.id.clone()),
                while_playing: false,
            },
            &mut |_, _| {},
        )
        .unwrap();
    let backups = vault.list().unwrap();
    let mut slots = HashMap::new();
    slots.insert(key.clone(), vault.slots(&key).unwrap());
    let v = &build_views(&scanned, &backups, &slots)[0];
    assert_eq!(v.status, GameStatus::Protected, "Main save matches the folder");
    assert_eq!(v.active_save, "Main save");
    assert_eq!(v.save_count, 2);
    vault.set_active(&key, &mid.id).unwrap();
    slots.insert(key.clone(), vault.slots(&key).unwrap());
    let v = &build_views(&scanned, &backups, &slots)[0];
    assert_eq!(v.status, GameStatus::Changed);
    assert_eq!(v.active_save, "Mid-game");
    // "Latest backup" means the latest of the save being played.
    let mid_latest = vault.latest_in_slot(&key, &mid.id).unwrap().unwrap();
    assert_eq!(v.last_backup, Some(mid_latest.created));
    vault.set_active(&key, MAIN_SLOT).unwrap();
    // A newer backup in Mid-game must not count as Main's latest.
    slots.insert(key.clone(), vault.slots(&key).unwrap());
    let main_latest = vault.latest_in_slot(&key, MAIN_SLOT).unwrap().unwrap();
    let v = &build_views(&scanned, &backups, &slots)[0];
    assert_eq!(v.last_backup, Some(main_latest.created));
}

#[test]
fn review_and_xbox_flags() {
    let (dir, p, m) = setup();
    let idx = ManifestIndex::new(&m);
    let vault = Vault::open(&dir.path().join("Vault")).unwrap();
    let mut scanned = scan(&p, &m, &idx, &Settings::default(), &[], &mut |_| {});
    let key = scanned[0].info.key.clone();
    backup(&vault, &scanned[0]);
    vault.set_review(&key, true).unwrap();
    let backups = vault.list().unwrap();
    let slots = vault.all_slots(&backups);
    let v = &build_views(&scanned, &backups, &slots)[0];
    assert_eq!(v.status, GameStatus::NeedsReview);
    assert!(v.can_switch);
    scanned[0].info.store = Store::Xbox;
    let v = &build_views(&scanned, &backups, &slots)[0];
    assert!(!v.can_switch, "Xbox app saves can't be swapped safely");
}

fn removed(key: &str, permanent: bool, signature: &str) -> RemovedGame {
    RemovedGame { key: key.into(), title: key.into(), permanent, at: Utc::now(), signature: signature.into() }
}

#[test]
fn removed_permanent_is_filtered_from_views() {
    let (dir, p, m) = setup();
    let idx = ManifestIndex::new(&m);
    let vault = Vault::open(&dir.path().join("Vault")).unwrap();
    let scanned = scan(&p, &m, &idx, &Settings::default(), &[], &mut |_| {});
    let views = build_views(&scanned, &vault.list().unwrap(), &HashMap::new());
    let kept = hide_removed(views, &[removed("Old Game", true, "")]);
    assert!(kept.is_empty());
}

#[test]
fn removed_permanent_hides_vault_only() {
    let (dir, p, m) = setup();
    let idx = ManifestIndex::new(&m);
    let vault = Vault::open(&dir.path().join("Vault")).unwrap();
    let scanned = scan(&p, &m, &idx, &Settings::default(), &[], &mut |_| {});
    backup(&vault, &scanned[0]);
    let views = build_views(&[], &vault.list().unwrap(), &HashMap::new());
    assert_eq!(views.len(), 1);
    assert!(hide_removed(views, &[removed("Old Game", true, "")]).is_empty());
    // The backup itself is untouched.
    assert_eq!(vault.list().unwrap().len(), 1);
}

#[test]
fn plain_removal_lasts_until_the_game_changes() {
    let (_dir, p, m) = setup();
    let idx = ManifestIndex::new(&m);
    let scanned = scan(&p, &m, &idx, &Settings::default(), &[], &mut |_| {});
    let sig = removal_signature(&scanned[0]);
    let records = vec![removed("Old Game", false, &sig), removed("Gone", true, "x")];
    // Same saves: the record stays.
    assert_eq!(refresh_removed(records.clone(), &scanned).len(), 2);
    // New progress: the plain removal ends, the permanent one stays.
    fs::write(p.ctx.app_data.clone().unwrap().join("OldStudio/Old Game/save.sav"), "v2 newer").unwrap();
    let rescanned = scan(&p, &m, &idx, &Settings::default(), &[], &mut |_| {});
    let left = refresh_removed(records, &rescanned);
    assert_eq!(left.iter().map(|r| r.key.as_str()).collect::<Vec<_>>(), vec!["Gone"]);
}

#[test]
fn store_round_trips_removed_games() {
    let dir = tempfile::tempdir().unwrap();
    let store = AppStore::new(dir.path().to_path_buf());
    assert!(store.load_removed().is_empty());
    store.save_removed(&[removed("Old Game", true, "")]).unwrap();
    assert_eq!(store.load_removed()[0].key, "Old Game");
}

#[test]
fn steam_games_launch_by_link_even_without_a_store_id() {
    let (_dir, p, m) = setup();
    let idx = ManifestIndex::new(&m);
    let mut scanned = scan(&p, &m, &idx, &Settings::default(), &[], &mut |_| {});
    scanned[0].info.store = Store::Steam;
    scanned[0].info.store_id = None;
    scanned[0].info.install_dir = std::path::PathBuf::from("C:/Steam/steamapps/common/Old Game");
    scanned[0].steam_id = Some(42);
    assert_eq!(build_views(&scanned, &[], &HashMap::new())[0].launch.as_deref(), Some("url"));
    scanned[0].steam_id = None;
    assert_eq!(build_views(&scanned, &[], &HashMap::new())[0].launch.as_deref(), Some("program"));
}

#[test]
fn own_cloud_marks_launchers_that_sync_and_games_a_cloud_overwrote() {
    let (_dir, p, m) = setup();
    let idx = ManifestIndex::new(&m);
    let mut scanned = scan(&p, &m, &idx, &Settings::default(), &[], &mut |_| {});
    scanned[0].info.store = Store::Steam;
    assert!(!build_views(&scanned, &[], &HashMap::new())[0].own_cloud);
    scanned[0].info.store = Store::Ubisoft;
    assert!(build_views(&scanned, &[], &HashMap::new())[0].own_cloud);
    scanned[0].info.store = Store::Steam;
    let state = crate::vault::SlotState {
        active: MAIN_SLOT.into(),
        slots: vec![],
        switched: None,
        review: false,
        settled: None,
        last_session: None,
        cloud_replaced: true,
        unfinished: None,
    };
    let slots = HashMap::from([(scanned[0].info.key.clone(), state)]);
    assert!(build_views(&scanned, &[], &slots)[0].own_cloud);
}

#[test]
fn last_played_is_when_the_newest_session_ended() {
    let (_dir, p, m) = setup();
    let idx = ManifestIndex::new(&m);
    let scanned = scan(&p, &m, &idx, &Settings::default(), &[], &mut |_| {});
    assert_eq!(build_views(&scanned, &[], &HashMap::new())[0].last_played, None);
    let end = chrono::Utc::now();
    let state = crate::vault::SlotState {
        active: MAIN_SLOT.into(),
        slots: vec![],
        switched: None,
        review: false,
        settled: None,
        last_session: Some(crate::vault::PlaySession { start: end - chrono::Duration::hours(1), end }),
        cloud_replaced: false,
        unfinished: None,
    };
    let slots = HashMap::from([(scanned[0].info.key.clone(), state)]);
    assert_eq!(build_views(&scanned, &[], &slots)[0].last_played, Some(end));
}

#[test]
fn console_mode_is_off_until_chosen() {
    assert!(!Settings::default().start_console);
    let old: Settings = serde_json::from_str(r#"{"retention": 3}"#).unwrap();
    assert!(!old.start_console);
}

#[test]
fn console_sounds_vibration_and_clock_start_on() {
    let d = Settings::default();
    assert!(d.console_sounds && d.console_vibration && d.console_clock && d.console_dim);
    assert_eq!(d.console_volume, 70);
    let old: Settings = serde_json::from_str(r#"{"retention": 3}"#).unwrap();
    assert!(old.console_sounds && old.console_vibration && old.console_clock && old.console_dim);
    assert_eq!(old.console_volume, 70);
    let quiet: Settings = serde_json::from_str(r#"{"consoleSounds": false, "consoleVolume": 0}"#).unwrap();
    assert!(!quiet.console_sounds);
    assert_eq!(quiet.console_volume, 0);
}
