use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use super::*;
use crate::archive::{ArchiveGame, ArchiveReader};
use crate::detect::SaveSet;
use crate::paths::PathContext;
use crate::platform::FakePlatform;
use crate::vault::{BackupKind, BackupRequest, Vault, MAIN_SLOT};

const KEY: &str = "Game";

struct Env {
    _dir: tempfile::TempDir,
    folder: PathBuf,
    ctx: PathContext,
    vault: Vault,
    platform: FakePlatform,
}

fn game() -> ArchiveGame {
    ArchiveGame { key: KEY.into(), title: "Game".into(), steam: None, gog: None }
}

fn live(env: &Env) -> SaveSet {
    let mut s = SaveSet::default();
    s.add_dir("<winAppData>/Studio/Game", &env.folder);
    s
}

/// Replace the save folder's contents with `files`.
fn set_folder(env: &Env, files: &[(&str, &str)]) {
    let _ = fs::remove_dir_all(&env.folder);
    fs::create_dir_all(&env.folder).unwrap();
    for (name, body) in files {
        let p = env.folder.join(name);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, body).unwrap();
    }
}

fn folder_state(env: &Env) -> BTreeMap<String, String> {
    walkdir::WalkDir::new(&env.folder)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .map(|e| {
            let rel = e.path().strip_prefix(&env.folder).unwrap().to_string_lossy().replace('\\', "/");
            (rel, fs::read_to_string(e.path()).unwrap())
        })
        .collect()
}

fn backup(env: &Env, slot: Option<&str>) {
    let s = live(env);
    env.vault
        .backup(
            BackupRequest {
                game: game(),
                saves: &s,
                label: None,
                kind: BackupKind::Manual,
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
}

/// Main save = {a.sav "end", b.sav}; Mid-game = {a.sav "mid", sub/c.sav}. Folder holds Main.
fn env() -> (Env, String) {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("Users/Ana");
    let ctx = PathContext { app_data: Some(home.join("AppData/Roaming")), home: Some(home.clone()), ..Default::default() };
    let env = Env {
        folder: home.join("AppData/Roaming/Studio/Game"),
        vault: Vault::open(&dir.path().join("Vault")).unwrap(),
        platform: FakePlatform::default(),
        ctx,
        _dir: dir,
    };
    set_folder(&env, &[("a.sav", "end"), ("b.sav", "b")]);
    backup(&env, None);
    let mid = env.vault.create_slot(KEY, "Mid-game").unwrap();
    set_folder(&env, &[("a.sav", "mid"), ("sub/c.sav", "c")]);
    backup(&env, Some(&mid.id));
    set_folder(&env, &[("a.sav", "end"), ("b.sav", "b")]);
    backup(&env, None);
    (env, mid.id)
}

fn request<'a>(env: &'a Env, live: &'a SaveSet, to: &str) -> SwitchRequest<'a> {
    SwitchRequest {
        game: game(),
        live,
        ctx: &env.ctx,
        store: "steam".into(),
        machine: "PC".into(),
        registry: None,
        to: to.into(),
    }
}

fn read_latest(env: &Env, slot: &str, file: &str) -> String {
    let e = env.vault.latest_in_slot(KEY, slot).unwrap().unwrap();
    let mut r = ArchiveReader::open(&e.path).unwrap();
    let f = r.manifest.files.iter().find(|f| f.path == file).unwrap().clone();
    String::from_utf8(r.read_file(&f).unwrap()).unwrap()
}

#[test]
fn switch_mirrors_target_and_keeps_progress() {
    let (env, mid) = env();
    // Play on: the game rewrites a.sav.
    fs::write(env.folder.join("a.sav"), "end, further").unwrap();
    let l = live(&env);
    let out = switch(&env.vault, &env.platform, request(&env, &l, &mid), &mut |_, _| {}).unwrap();
    assert_eq!(out.from, MAIN_SLOT);
    assert_eq!(out.to, mid);
    assert_eq!(out.removed, 1, "b.sav belongs to Main only");
    let want: BTreeMap<String, String> =
        [("a.sav", "mid"), ("sub/c.sav", "c")].iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
    assert_eq!(folder_state(&env), want);
    assert_eq!(env.vault.slots(KEY).unwrap().active, mid);
    assert!(out.saved_progress.is_some());
    assert_eq!(read_latest(&env, MAIN_SLOT, "a.sav"), "end, further");
    crate::autosave::settle(&env.vault, KEY, &live(&env)).unwrap();

    // And back again: Main is restored exactly, including b.sav.
    let l = live(&env);
    let back = switch(&env.vault, &env.platform, request(&env, &l, MAIN_SLOT), &mut |_, _| {}).unwrap();
    assert!(back.saved_progress.is_none(), "Mid-game was unchanged");
    let want: BTreeMap<String, String> =
        [("a.sav", "end, further"), ("b.sav", "b")].iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
    assert_eq!(folder_state(&env), want);
}

#[test]
fn switch_skips_duplicate_progress_backup() {
    let (env, mid) = env();
    let before = env.vault.list().unwrap().len();
    let l = live(&env);
    let out = switch(&env.vault, &env.platform, request(&env, &l, &mid), &mut |_, _| {}).unwrap();
    assert!(out.saved_progress.is_none());
    assert_eq!(env.vault.list().unwrap().len(), before);
}

#[test]
fn switch_rolls_back_on_failure() {
    let (env, mid) = env();
    fs::write(env.folder.join("a.sav"), "end, further").unwrap();
    // Something in the way: a folder where Mid-game's file must go.
    fs::create_dir_all(env.folder.join("sub/c.sav/blocker")).unwrap();
    fs::write(env.folder.join("sub/c.sav/blocker/x"), "x").unwrap();
    let l = live(&env);
    let err = switch(&env.vault, &env.platform, request(&env, &l, &mid), &mut |_, _| {}).unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("Main save was put back"), "{msg}");
    // The app shows the part before "Details:"; what happened to the save must be in it.
    let shown = msg.split(" Details: ").next().unwrap();
    assert!(shown.contains("Main save was put back"), "{msg}");
    let state = folder_state(&env);
    assert_eq!(state.get("a.sav").map(String::as_str), Some("end, further"));
    assert_eq!(state.get("b.sav").map(String::as_str), Some("b"));
    assert_eq!(env.vault.slots(KEY).unwrap().active, MAIN_SLOT);
}

#[test]
fn switch_to_empty_or_same_slot_errors() {
    let (env, _mid) = env();
    let l = live(&env);
    assert!(switch(&env.vault, &env.platform, request(&env, &l, MAIN_SLOT), &mut |_, _| {}).is_err());
    let empty = env.vault.create_slot(KEY, "Empty").unwrap();
    let err = switch(&env.vault, &env.platform, request(&env, &l, &empty.id), &mut |_, _| {}).unwrap_err();
    assert!(err.to_string().contains("Empty"), "{err}");
    assert_eq!(env.vault.slots(KEY).unwrap().active, MAIN_SLOT);
}

#[test]
fn running_program_matches_install_dir() {
    let mut p = FakePlatform::default();
    p.running = vec![PathBuf::from("C:/Games/ELDEN RING/Game/eldenring.exe"), PathBuf::from("C:/Windows/explorer.exe")];
    assert_eq!(running_program(&p, Path::new("C:\\Games\\Elden Ring")).as_deref(), Some("eldenring.exe"));
    assert_eq!(running_program(&p, Path::new("C:/Games/Elden")), None, "prefix must end at a folder");
    assert_eq!(running_program(&p, Path::new("")), None);
}
