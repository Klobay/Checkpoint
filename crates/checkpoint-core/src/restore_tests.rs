use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use filetime::{set_file_mtime, FileTime};

use super::*;
use crate::archive::ArchiveGame;
use crate::detect::SaveSet;
use crate::paths::PathContext;
use crate::platform::FakePlatform;
use crate::vault::{BackupKind, BackupRequest, Vault};

struct Env {
    dir: tempfile::TempDir,
    ctx: PathContext,
    vault: Vault,
    archive: PathBuf,
}

fn target(env: &Env) -> PathBuf {
    env.dir.path().join("Users/Ana/AppData/Roaming/Studio/Game")
}

/// Archive made on "PC A" with three files; the restore target is "PC B" (Ana).
fn env() -> Env {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("pcA/Roaming/Studio/Game");
    fs::create_dir_all(src.join("slots")).unwrap();
    fs::write(src.join("slots/a.sav"), "archive-a").unwrap();
    fs::write(src.join("slots/b.sav"), "archive-b").unwrap();
    fs::write(src.join("c.sav"), "same").unwrap();
    fs::write(src.join("new.sav"), "brand new").unwrap();
    let t0 = FileTime::from_unix_time(1_700_000_000, 0);
    for f in ["slots/a.sav", "slots/b.sav", "c.sav", "new.sav"] {
        set_file_mtime(src.join(f), t0).unwrap();
    }
    let mut saves = SaveSet::default();
    saves.add_dir("<winAppData>/Studio/Game", &src);
    let vault = Vault::open(&dir.path().join("Vault")).unwrap();
    let e = vault
        .backup(
            BackupRequest {
                game: ArchiveGame { key: "Game".into(), title: "Game".into(), steam: None, gog: None },
                saves: &saves,
                label: None,
                kind: BackupKind::Manual,
                machine: "PC-A".into(),
                store: "steam".into(),
                registry: None,
                slot: None,
                while_playing: false,
            },
            &mut |_, _| {},
        )
        .unwrap();
    let home = dir.path().join("Users/Ana");
    let ctx = PathContext { app_data: Some(home.join("AppData/Roaming")), home: Some(home), ..Default::default() };
    let env = Env { archive: e.path.clone(), ctx, vault, dir };
    // Existing saves on PC B
    let t = target(&env);
    fs::create_dir_all(t.join("slots")).unwrap();
    fs::write(t.join("slots/a.sav"), "disk-a-newer").unwrap();
    set_file_mtime(t.join("slots/a.sav"), FileTime::from_unix_time(1_800_000_000, 0)).unwrap();
    fs::write(t.join("slots/b.sav"), "disk-b-older").unwrap();
    set_file_mtime(t.join("slots/b.sav"), FileTime::from_unix_time(1_600_000_000, 0)).unwrap();
    fs::write(t.join("c.sav"), "same").unwrap();
    env
}

fn status_of<'a>(p: &'a RestorePlan, rel: &str) -> &'a FileStatus {
    &p.items.iter().find(|i| i.rel == rel).unwrap().status
}

#[test]
fn plan_classifies_new_identical_newer_older() {
    let e = env();
    let p = plan(&e.archive, &e.ctx, &HashMap::new()).unwrap();
    assert_eq!(p.roots[0].target.as_deref(), Some(target(&e).as_path()));
    assert_eq!(*status_of(&p, "slots/a.sav"), FileStatus::DiskNewer);
    assert_eq!(*status_of(&p, "slots/b.sav"), FileStatus::DiskOlder);
    assert_eq!(*status_of(&p, "c.sav"), FileStatus::Identical);
    assert_eq!(*status_of(&p, "new.sav"), FileStatus::New);
    assert_eq!(p.overwrites, 2);
    assert_eq!(p.game.key, "Game");
}

#[test]
fn apply_writes_atomically_and_creates_safety_backup() {
    let e = env();
    let p = plan(&e.archive, &e.ctx, &HashMap::new()).unwrap();
    // Safety cannot be turned off when files would be overwritten.
    let out = apply(&p, &e.vault, &FakePlatform::default(), false, &mut |_, _| {}).unwrap();
    assert!(out.failed.is_none());
    assert_eq!(out.written, 3);
    assert_eq!(out.skipped, 1);
    let t = target(&e);
    assert_eq!(fs::read_to_string(t.join("slots/a.sav")).unwrap(), "archive-a");
    assert_eq!(fs::read_to_string(t.join("new.sav")).unwrap(), "brand new");
    let safety = out.safety_backup.as_ref().expect("safety backup");
    assert_eq!(safety.kind, BackupKind::Safety);
    assert_eq!(safety.file_count, 2, "only overwritten files are copied");
    assert!(fs::read_dir(t.join("slots")).unwrap().all(|f| !f.unwrap().file_name().to_string_lossy().contains("checkpoint-tmp")));
}

#[test]
fn apply_stops_on_error_and_undo_restores_original() {
    let e = env();
    let t = target(&e);
    // "new.sav" can't be written: a folder with that name is in the way.
    fs::create_dir_all(t.join("new.sav/blocker")).unwrap();
    let p = plan(&e.archive, &e.ctx, &HashMap::new()).unwrap();
    let out = apply(&p, &e.vault, &FakePlatform::default(), true, &mut |_, _| {}).unwrap();
    assert!(out.failed.is_some(), "error reported");
    assert!(out.safety_backup.is_some());
    undo(&out, &e.vault, &FakePlatform::default()).unwrap();
    assert_eq!(fs::read_to_string(t.join("slots/a.sav")).unwrap(), "disk-a-newer");
    assert_eq!(fs::read_to_string(t.join("slots/b.sav")).unwrap(), "disk-b-older");
    assert_eq!(fs::read_to_string(t.join("c.sav")).unwrap(), "same");
}

#[test]
fn undo_removes_files_the_restore_created() {
    let e = env();
    let t = target(&e);
    let p = plan(&e.archive, &e.ctx, &HashMap::new()).unwrap();
    let out = apply(&p, &e.vault, &FakePlatform::default(), true, &mut |_, _| {}).unwrap();
    assert!(t.join("new.sav").exists());
    undo(&out, &e.vault, &FakePlatform::default()).unwrap();
    assert!(!t.join("new.sav").exists());
    assert_eq!(fs::read_to_string(t.join("slots/a.sav")).unwrap(), "disk-a-newer");
}

#[test]
fn unresolved_root_requires_override() {
    let e = env();
    let ctx = PathContext::default(); // no AppData known
    let p = plan(&e.archive, &ctx, &HashMap::new()).unwrap();
    assert!(p.roots[0].target.is_none());
    assert!(p.items.iter().all(|i| i.status == FileStatus::New));
    assert!(apply(&p, &e.vault, &FakePlatform::default(), true, &mut |_, _| {}).is_err());
    let chosen = e.dir.path().join("Chosen");
    let p = plan(&e.archive, &ctx, &HashMap::from([(0usize, chosen.clone())])).unwrap();
    let out = apply(&p, &e.vault, &FakePlatform::default(), true, &mut |_, _| {}).unwrap();
    assert_eq!(out.written, 4);
    assert!(chosen.join("slots/a.sav").is_file());
}

#[test]
fn steam_user_id_remapped_to_only_local_account() {
    let dir = tempfile::tempdir().unwrap();
    let steam_a = dir.path().join("SteamA");
    fs::create_dir_all(steam_a.join("userdata/111/504230/remote")).unwrap();
    fs::write(steam_a.join("userdata/111/504230/remote/0.celeste"), "c").unwrap();
    let mut saves = SaveSet::default();
    saves.add_dir("<root>/userdata", &steam_a.join("userdata"));
    let vault = Vault::open(&dir.path().join("Vault")).unwrap();
    let e = vault
        .backup(
            BackupRequest {
                game: ArchiveGame { key: "Celeste".into(), title: "Celeste".into(), steam: Some(504230), gog: None },
                saves: &saves,
                label: None,
                kind: BackupKind::Manual,
                machine: "A".into(),
                store: "steam".into(),
                registry: None,
                slot: None,
                while_playing: false,
            },
            &mut |_, _| {},
        )
        .unwrap();
    let steam_b = dir.path().join("SteamB");
    fs::create_dir_all(steam_b.join("userdata/222")).unwrap();
    let ctx = PathContext::default().for_game(Some(steam_b.clone()), None);
    let p = plan(&e.path, &ctx, &HashMap::new()).unwrap();
    assert_eq!(p.items[0].target_rel, "222/504230/remote/0.celeste");
    apply(&p, &vault, &FakePlatform::default(), true, &mut |_, _| {}).unwrap();
    assert!(Path::new(&steam_b.join("userdata/222/504230/remote/0.celeste")).is_file());
}

/// Forza Horizon 5 keeps saves in `userdata/<id>/1551360/remote/<id>`: the account id is
/// in the path twice, and both must move to the account on this PC, or the save lands
/// beside the player's own folder instead of replacing it.
#[test]
fn steam_user_id_inside_the_save_path_is_remapped_too() {
    let dir = tempfile::tempdir().unwrap();
    let steam_a = dir.path().join("SteamA");
    let remote = steam_a.join("userdata/111/1551360/remote");
    fs::create_dir_all(remote.join("111")).unwrap();
    fs::write(remote.join("111/save.dat"), "a").unwrap();
    // The same account as a 64-bit Steam ID (76561197960265728 + 111).
    fs::create_dir_all(remote.join("76561197960265839")).unwrap();
    fs::write(remote.join("76561197960265839/profile.dat"), "b").unwrap();
    let mut saves = SaveSet::default();
    saves.add_dir("<root>/userdata", &steam_a.join("userdata"));
    let vault = Vault::open(&dir.path().join("Vault")).unwrap();
    let e = vault
        .backup(
            BackupRequest {
                game: ArchiveGame { key: "Forza Horizon 5".into(), title: "Forza Horizon 5".into(), steam: Some(1551360), gog: None },
                saves: &saves,
                label: None,
                kind: BackupKind::Manual,
                machine: "A".into(),
                store: "steam".into(),
                registry: None,
                slot: None,
                while_playing: false,
            },
            &mut |_, _| {},
        )
        .unwrap();
    let steam_b = dir.path().join("SteamB");
    fs::create_dir_all(steam_b.join("userdata/222")).unwrap();
    let ctx = PathContext::default().for_game(Some(steam_b.clone()), None);
    let p = plan(&e.path, &ctx, &HashMap::new()).unwrap();
    let mut targets: Vec<&str> = p.items.iter().map(|i| i.target_rel.as_str()).collect();
    targets.sort();
    assert_eq!(targets, vec!["222/1551360/remote/222/save.dat", "222/1551360/remote/76561197960265950/profile.dat"]);
}

fn files_in(dir: &Path) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = walkdir::WalkDir::new(dir)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .map(|e| (e.path().strip_prefix(dir).unwrap().to_string_lossy().replace('\\', "/"), fs::read_to_string(e.path()).unwrap()))
        .collect();
    out.sort();
    out
}

/// A restore that can't finish leaves the player's files as they were.
#[test]
fn a_restore_that_stops_puts_everything_back_by_itself() {
    let e = env();
    let t = target(&e);
    fs::create_dir_all(t.join("new.sav/blocker")).unwrap();
    let before = files_in(&t);
    let p = plan(&e.archive, &e.ctx, &HashMap::new()).unwrap();
    let out = apply(&p, &e.vault, &FakePlatform::default(), true, &mut |_, _| {}).unwrap();
    assert!(out.failed.is_some());
    assert!(out.put_back);
    assert_eq!(files_in(&t), before);
}

/// Windows refusing the game's registry key.
struct LockedRegistry;

impl Platform for LockedRegistry {
    fn base_context(&self) -> PathContext {
        PathContext::default()
    }
    fn reg_str(&self, _: crate::platform::Hive, _: &str, _: &str) -> Option<String> {
        None
    }
    fn reg_subkeys(&self, _: crate::platform::Hive, _: &str) -> Vec<String> {
        Vec::new()
    }
    fn fixed_drives(&self) -> Vec<PathBuf> {
        Vec::new()
    }
    fn machine_name(&self) -> String {
        "PC-B".into()
    }
    fn reg_import(&self, _: &serde_json::Value) -> Result<()> {
        Err(Error::msg("Access is denied."))
    }
}

/// Files of one save with the registry settings of another are a mix as well.
#[test]
fn a_registry_that_cant_be_written_puts_the_files_back_and_says_what_went_wrong() {
    let e = env();
    let t = target(&e);
    let mut saves = SaveSet::default();
    saves.add_dir("<winAppData>/Studio/Game", &e.dir.path().join("pcA/Roaming/Studio/Game"));
    let backup = e
        .vault
        .backup(
            BackupRequest {
                game: ArchiveGame { key: "Game".into(), title: "Game".into(), steam: None, gog: None },
                saves: &saves,
                label: None,
                kind: BackupKind::Manual,
                machine: "PC-A".into(),
                store: "steam".into(),
                registry: Some(serde_json::json!({ "HKEY_CURRENT_USER/Software/Game": {} })),
                slot: None,
                while_playing: false,
            },
            &mut |_, _| {},
        )
        .unwrap();
    let before = files_in(&t);
    let p = plan(&backup.path, &e.ctx, &HashMap::new()).unwrap();
    let out = apply(&p, &e.vault, &LockedRegistry, true, &mut |_, _| {}).unwrap();
    assert!(out.put_back);
    assert_eq!(files_in(&t), before);
    let why = out.failed.unwrap();
    assert!(why.contains("registry") && why.contains("Access is denied."), "{why}");
    assert!(!why.contains("were restored"), "says the opposite of what happened: {why}");
}

#[test]
fn a_damaged_backup_is_noticed_before_anything_is_written() {
    let e = env();
    let t = target(&e);
    let before = files_in(&t);
    let hash = ArchiveReader::open(&e.archive).unwrap().manifest.files.iter().find(|f| f.path == "slots/b.sav").unwrap().sha256.clone();
    fs::write(e.vault.objects().path(&hash), b"rubbish").unwrap();
    let p = plan(&e.archive, &e.ctx, &HashMap::new()).unwrap();
    let err = apply(&p, &e.vault, &FakePlatform::default(), true, &mut |_, _| panic!("wrote something")).unwrap_err().to_string();
    assert!(err.contains("Nothing was changed"), "{err}");
    assert_eq!(files_in(&t), before);
    assert_eq!(e.vault.list().unwrap().len(), 1, "no safety backup for a restore that never began");
}

/// Files the game made after the backup: listed, removed when asked for, kept in the
/// backup made first, and back again after undo.
#[test]
fn newer_files_can_be_cleared_so_the_folder_is_exactly_as_it_was() {
    let e = env();
    let t = target(&e);
    fs::create_dir_all(t.join("later")).unwrap();
    fs::write(t.join("later/d.sav"), "made after").unwrap();
    let mut live = SaveSet::default();
    live.add_dir("<winAppData>/Studio/Game", &t);
    let before = files_in(&t);
    let mut p = plan(&e.archive, &e.ctx, &HashMap::new()).unwrap();
    p.find_extras(&live);
    assert_eq!(p.extras.iter().map(|x| x.rel.as_str()).collect::<Vec<_>>(), ["later/d.sav"]);

    // Left alone unless asked.
    let out = apply(&p, &e.vault, &FakePlatform::default(), true, &mut |_, _| {}).unwrap();
    assert_eq!(out.removed, 0);
    assert!(t.join("later/d.sav").is_file());
    undo(&out, &e.vault, &FakePlatform::default()).unwrap();
    assert_eq!(files_in(&t), before);

    p.clear_extras = true;
    let out = apply(&p, &e.vault, &FakePlatform::default(), true, &mut |_, _| {}).unwrap();
    assert_eq!(out.removed, 1);
    assert!(!t.join("later").exists());
    assert_eq!(out.safety_backup.as_ref().unwrap().file_count, 3);
    undo(&out, &e.vault, &FakePlatform::default()).unwrap();
    assert_eq!(files_in(&t), before);
}
