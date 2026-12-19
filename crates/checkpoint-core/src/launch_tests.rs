use std::fs;
use std::path::{Path, PathBuf};

use super::*;

fn touch(p: &Path) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, b"MZ").unwrap();
}

#[test]
fn steam_epic_ubisoft_urls() {
    let dir = Path::new("C:/Games/X");
    assert_eq!(launch_target(Store::Steam, Some("367520"), dir, None), Launch::Url("steam://rungameid/367520".into()));
    assert_eq!(
        launch_target(Store::Epic, Some("Fortnite"), dir, None),
        Launch::Url("com.epicgames.launcher://apps/Fortnite?action=launch&silent=true".into())
    );
    assert_eq!(launch_target(Store::Ubisoft, Some("720"), dir, None), Launch::Url("uplay://launch/720/0".into()));
}

#[test]
fn xbox_and_saves_only_have_no_launch() {
    let dir = tempfile::tempdir().unwrap();
    touch(&dir.path().join("game.exe"));
    assert_eq!(launch_target(Store::Xbox, Some("x"), dir.path(), None), Launch::None);
    assert_eq!(launch_target(Store::SavesOnly, None, dir.path(), None), Launch::None);
    assert_eq!(launch_target(Store::Gog, Some("1"), Path::new(""), None), Launch::None);
}

#[test]
fn program_candidates_skip_helpers() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    for name in ["unins000.exe", "Setup.exe", "UnityCrashHandler64.exe", "_CommonRedist/vc_redist.x64.exe", "bin/Game.exe", "bin/x64/Tool.exe", "a/b/c/deep.exe", "readme.txt"] {
        touch(&d.join(name));
    }
    assert_eq!(program_candidates(d), vec![d.join("bin/Game.exe"), d.join("bin/x64/Tool.exe")]);
}

#[test]
fn single_top_level_program_wins() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    for name in ["Game.exe", "tools/Editor.exe", "unins000.exe"] {
        touch(&d.join(name));
    }
    assert_eq!(program_candidates(d), vec![d.join("Game.exe")]);
    assert_eq!(launch_target(Store::Gog, Some("1"), d, None), Launch::Program(d.join("Game.exe")));
}

#[test]
fn several_programs_ask_unless_one_was_chosen() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    touch(&d.join("Game.exe"));
    touch(&d.join("Launcher.exe"));
    assert_eq!(launch_target(Store::Manual, None, d, None), Launch::Pick(vec![d.join("Game.exe"), d.join("Launcher.exe")]));
    assert_eq!(launch_target(Store::Manual, None, d, Some(&d.join("Launcher.exe"))), Launch::Program(d.join("Launcher.exe")));
}

#[test]
fn chosen_program_outside_folder_is_ignored() {
    let dir = tempfile::tempdir().unwrap();
    let other = tempfile::tempdir().unwrap();
    touch(&dir.path().join("Game.exe"));
    touch(&other.path().join("evil.exe"));
    let chosen: PathBuf = other.path().join("evil.exe");
    assert_eq!(launch_target(Store::Ea, None, dir.path(), Some(&chosen)), Launch::Program(dir.path().join("Game.exe")));
}

#[test]
fn has_cloud_finds_remotecache() {
    let dir = tempfile::tempdir().unwrap();
    let steam = dir.path();
    touch(&steam.join("userdata/111/504230/remotecache.vdf"));
    assert!(crate::detect::steam::has_cloud(steam, "504230"));
    assert!(!crate::detect::steam::has_cloud(steam, "367520"));
}

#[test]
fn launch_kind_without_reading_the_folder() {
    let dir = Path::new("C:/Games/X");
    assert_eq!(launch_kind(Store::Steam, Some("1"), dir), Some("url"));
    assert_eq!(launch_kind(Store::Steam, None, dir), Some("program"));
    assert_eq!(launch_kind(Store::Gog, Some("1"), dir), Some("program"));
    assert_eq!(launch_kind(Store::Xbox, Some("1"), dir), None);
    assert_eq!(launch_kind(Store::Manual, None, Path::new("")), None);
}
