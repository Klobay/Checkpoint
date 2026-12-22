use std::fs;
use std::path::PathBuf;

use super::*;
use crate::archive::ArchiveGame;
use crate::detect::SaveSet;
use crate::paths::PathContext;
use crate::platform::FakePlatform;
use crate::switch::{switch, SwitchRequest};
use crate::vault::{BackupKind, BackupRequest, Vault, MAIN_SLOT};

const KEY: &str = "Game";

struct Env {
    _dir: tempfile::TempDir,
    folder: PathBuf,
    ctx: PathContext,
    vault: Vault,
}

fn game() -> ArchiveGame {
    ArchiveGame { key: KEY.into(), title: "Game".into(), steam: None, gog: None }
}

fn live(env: &Env) -> SaveSet {
    let mut s = SaveSet::default();
    s.add_dir("<winAppData>/Studio/Game", &env.folder);
    s
}

fn set_folder(env: &Env, files: &[(&str, &str)]) {
    let _ = fs::remove_dir_all(&env.folder);
    fs::create_dir_all(&env.folder).unwrap();
    for (name, body) in files {
        fs::write(env.folder.join(name), body).unwrap();
    }
    // New timestamps every time, like a sync tool or the game rewriting files.
    std::thread::sleep(std::time::Duration::from_millis(1100));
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
}

/// Main = {a.sav "end"}; Mid-game = {a.sav "mid"}. Folder holds Main.
fn env() -> (Env, String) {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("Users/Ana");
    let env = Env {
        folder: home.join("AppData/Roaming/Studio/Game"),
        ctx: PathContext { app_data: Some(home.join("AppData/Roaming")), home: Some(home.clone()), ..Default::default() },
        vault: Vault::open(&dir.path().join("Vault")).unwrap(),
        _dir: dir,
    };
    set_folder(&env, &[("a.sav", "mid")]);
    let mid = env.vault.create_slot(KEY, "Mid-game").unwrap();
    backup(&env, Some(&mid.id));
    set_folder(&env, &[("a.sav", "end")]);
    backup(&env, Some(MAIN_SLOT));
    (env, mid.id)
}

fn do_switch(env: &Env, to: &str) {
    let l = live(env);
    switch(
        &env.vault,
        &FakePlatform::default(),
        SwitchRequest { game: game(), live: &l, ctx: &env.ctx, store: "steam".into(), machine: "PC".into(), registry: None, to: to.into() },
        &mut |_, _| {},
    )
    .unwrap();
}

#[test]
fn recognises_other_save() {
    let (env, mid) = env();
    // Something put Mid-game's exact files back (e.g. a cloud download), with new timestamps.
    set_folder(&env, &[("a.sav", "mid")]);
    assert_eq!(matching_slot(&env.vault, KEY, &live(&env)).unwrap(), Some(mid.clone()));
    assert_eq!(decide(&env.vault, KEY, &live(&env), true).unwrap(), AutoAction::Recognised(mid));
}

#[test]
fn same_content_as_active_is_nothing() {
    let (env, _mid) = env();
    set_folder(&env, &[("a.sav", "end")]);
    assert_eq!(decide(&env.vault, KEY, &live(&env), false).unwrap(), AutoAction::Nothing);
}

#[test]
fn new_progress_backs_up() {
    let (env, _mid) = env();
    set_folder(&env, &[("a.sav", "end, further")]);
    assert_eq!(matching_slot(&env.vault, KEY, &live(&env)).unwrap(), None);
    assert_eq!(decide(&env.vault, KEY, &live(&env), false).unwrap(), AutoAction::Backup);
    // Extra or missing files are new content too.
    set_folder(&env, &[("a.sav", "end"), ("b.sav", "b")]);
    assert_eq!(decide(&env.vault, KEY, &live(&env), false).unwrap(), AutoAction::Backup);
}

#[test]
fn switch_sets_mark() {
    let (env, mid) = env();
    let before = chrono::Utc::now() - chrono::Duration::seconds(1);
    do_switch(&env, &mid);
    let mark = env.vault.slots(KEY).unwrap().switched.expect("mark");
    assert_eq!(mark.to, mid);
    assert!(!mark.played);
    assert!(mark.at >= before);
}

#[test]
fn unplayed_change_after_switch_needs_review() {
    let (env, mid) = env();
    do_switch(&env, &mid);
    set_folder(&env, &[("a.sav", "something else")]);
    assert_eq!(decide(&env.vault, KEY, &live(&env), false).unwrap(), AutoAction::Review);
    assert_eq!(decide(&env.vault, KEY, &live(&env), true).unwrap(), AutoAction::Backup, "caller saw it played");
    env.vault.mark_played(KEY).unwrap();
    assert!(env.vault.slots(KEY).unwrap().switched.unwrap().played);
    assert_eq!(decide(&env.vault, KEY, &live(&env), false).unwrap(), AutoAction::Backup);
    env.vault.clear_switch(KEY).unwrap();
    assert!(env.vault.slots(KEY).unwrap().switched.is_none());
}

#[test]
fn pending_review_does_nothing() {
    let (env, mid) = env();
    do_switch(&env, &mid);
    set_folder(&env, &[("a.sav", "something else")]);
    env.vault.set_review(KEY, true).unwrap();
    assert!(env.vault.slots(KEY).unwrap().review);
    assert_eq!(decide(&env.vault, KEY, &live(&env), true).unwrap(), AutoAction::Nothing);
    env.vault.set_review(KEY, false).unwrap();
    assert!(!env.vault.slots(KEY).unwrap().review);
}

fn in_step_now(env: &Env) -> bool {
    let state = env.vault.slots(KEY).unwrap();
    let latest = env.vault.latest_in_slot(KEY, &state.active).unwrap().unwrap();
    crate::vault::in_step(&latest, state.settled.as_ref(), &crate::vault::fingerprint(&live(env)))
}

#[test]
fn settle_marks_same_content_with_new_dates_as_backed_up() {
    let (env, _mid) = env();
    // Main's files written back with today's date, as a restore does.
    set_folder(&env, &[("a.sav", "end")]);
    assert!(!in_step_now(&env), "new dates alone look like a change");
    assert!(settle(&env.vault, KEY, &live(&env)).unwrap());
    assert!(in_step_now(&env));
}

#[test]
fn settle_only_when_content_matches_newest() {
    let (env, _mid) = env();
    // An older state of Main (or anything else) is not what its newest backup holds.
    set_folder(&env, &[("a.sav", "older")]);
    assert!(!settle(&env.vault, KEY, &live(&env)).unwrap());
    assert!(!in_step_now(&env));
}

#[test]
fn settled_state_ends_with_next_backup() {
    let (env, _mid) = env();
    set_folder(&env, &[("a.sav", "end")]);
    assert!(settle(&env.vault, KEY, &live(&env)).unwrap());
    let settled = env.vault.slots(KEY).unwrap().settled.unwrap();
    set_folder(&env, &[("a.sav", "later")]);
    backup(&env, None);
    let latest = env.vault.latest_in_slot(KEY, MAIN_SLOT).unwrap().unwrap();
    assert!(!crate::vault::in_step(&latest, Some(&settled), &settled.fingerprint));
}

#[test]
fn switching_back_after_settle_stores_no_copy() {
    let (env, mid) = env();
    do_switch(&env, &mid);
    assert!(settle(&env.vault, KEY, &live(&env)).unwrap());
    let before = env.vault.list().unwrap().len();
    do_switch(&env, MAIN_SLOT);
    assert_eq!(env.vault.list().unwrap().len(), before, "Mid-game was unchanged: nothing new to keep");
}

/// Main = {a "main-a", b "main-b", cfg "same"}; Other = {a "o-a", b "o-b", cfg "same"}.
/// Main is being played.
fn two_saves() -> (Env, String) {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("Users/Ana");
    let env = Env {
        folder: home.join("AppData/Roaming/Studio/Game"),
        ctx: PathContext { app_data: Some(home.join("AppData/Roaming")), home: Some(home.clone()), ..Default::default() },
        vault: Vault::open(&dir.path().join("Vault")).unwrap(),
        _dir: dir,
    };
    set_folder(&env, &[("a.sav", "o-a"), ("b.sav", "o-b"), ("cfg.ini", "same")]);
    let other = env.vault.create_slot(KEY, "Other").unwrap();
    backup(&env, Some(&other.id));
    set_folder(&env, &[("a.sav", "main-a"), ("b.sav", "main-b"), ("cfg.ini", "same")]);
    backup(&env, Some(MAIN_SLOT));
    (env, other.id)
}

#[test]
fn other_save_put_back_by_a_cloud_is_claimed() {
    let (env, other) = two_saves();
    set_folder(&env, &[("a.sav", "o-a"), ("b.sav", "o-b"), ("cfg.ini", "same")]);
    assert_eq!(claimed_by(&env.vault, KEY, &live(&env)).unwrap(), Some(other));
}

#[test]
fn more_files_like_another_save_is_a_claim() {
    // The cloud put the other save back, then the game saved a little.
    let (env, other) = two_saves();
    set_folder(&env, &[("a.sav", "o-a"), ("b.sav", "o-b, further"), ("cfg.ini", "same")]);
    assert_eq!(claimed_by(&env.vault, KEY, &live(&env)).unwrap(), Some(other));
}

#[test]
fn progress_in_the_played_save_is_not_claimed() {
    let (env, _other) = two_saves();
    set_folder(&env, &[("a.sav", "main-a2"), ("b.sav", "main-b2"), ("cfg.ini", "same")]);
    assert_eq!(claimed_by(&env.vault, KEY, &live(&env)).unwrap(), None);
    set_folder(&env, &[("a.sav", "main-a"), ("b.sav", "main-b2"), ("cfg.ini", "same")]);
    assert_eq!(claimed_by(&env.vault, KEY, &live(&env)).unwrap(), None);
}

#[test]
fn shared_identical_file_is_not_a_claim() {
    let (env, _other) = two_saves();
    set_folder(&env, &[("a.sav", "new"), ("b.sav", "new"), ("cfg.ini", "same")]);
    assert_eq!(claimed_by(&env.vault, KEY, &live(&env)).unwrap(), None);
}

#[test]
fn unrelated_files_are_not_claimed() {
    let (env, _mid) = env();
    set_folder(&env, &[("a.sav", "anything")]);
    assert_eq!(claimed_by(&env.vault, KEY, &live(&env)).unwrap(), None);
}
