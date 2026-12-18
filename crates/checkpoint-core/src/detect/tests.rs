use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use super::*;
use crate::manifest::{Manifest, ManifestIndex};
use crate::paths::PathContext;
use crate::platform::{FakePlatform, Hive};

const YAML: &str = r#"
Hollow Knight:
  files:
    "<home>/AppData/LocalLow/Team Cherry/Hollow Knight/*.dat":
      tags: [save]
  installDir:
    Hollow Knight: {}
  steam:
    id: 367520
Celeste:
  files:
    "<root>/userdata/<storeUserId>/504230/remote":
      tags: [save]
      when: [{os: windows, store: steam}]
    "<base>/Saves":
      tags: [save]
  installDir:
    Celeste: {}
  steam:
    id: 504230
  gog:
    id: 1497767434
Hades:
  files:
    "<winDocuments>/Saved Games/Hades":
      tags: [save]
  installDir:
    Hades: {}
  steam:
    id: 1145360
Old Game:
  files:
    "<winAppData>/OldStudio/Old Game/save.sav":
      tags: [save]
  installDir:
    Old Game: {}
Weird Install:
  files:
    "<base>/savedata":
      tags: [save]
  installDir:
    Weird Install: {}
"#;

struct Fixture {
    _dir: tempfile::TempDir,
    root: PathBuf,
    platform: FakePlatform,
    manifest: Manifest,
}

fn write(p: &Path, content: &str) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, content).unwrap();
}

fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();
    let home = root.join("Users/Ana");
    let steam = root.join("Steam");
    let lib2 = root.join("D/SteamLibrary");

    // Steam: main install + second library, new-format libraryfolders.vdf
    write(
        &steam.join("steamapps/libraryfolders.vdf"),
        &format!(
            "\"libraryfolders\"\n{{\n\t\"0\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n\t\"1\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t\t// comment\n\t\t\"apps\" {{ \"367520\" \"123\" }}\n\t}}\n}}\n",
            steam.to_string_lossy().replace('\\', "\\\\"),
            lib2.to_string_lossy().replace('\\', "\\\\")
        ),
    );
    write(
        &lib2.join("steamapps/appmanifest_367520.acf"),
        "\"AppState\"\n{\n\t\"appid\"\t\t\"367520\"\n\t\"name\"\t\t\"Hollow Knight\"\n\t\"installdir\"\t\t\"Hollow Knight\"\n}\n",
    );
    fs::create_dir_all(lib2.join("steamapps/common/Hollow Knight")).unwrap();
    write(
        &steam.join("steamapps/appmanifest_504230.acf"),
        "\"AppState\" { \"appid\" \"504230\" \"name\" \"Celeste\" \"installdir\" \"Celeste\" }",
    );
    fs::create_dir_all(steam.join("steamapps/common/Celeste")).unwrap();
    write(
        &steam.join("steamapps/appmanifest_228980.acf"),
        "\"AppState\" { \"appid\" \"228980\" \"name\" \"Steamworks Common Redistributables\" \"installdir\" \"Steamworks Shared\" }",
    );
    write(
        &steam.join("steamapps/appmanifest_999.acf"),
        "\"AppState\" { \"appid\" \"999\" \"name\" \"Unknown Indie\" \"installdir\" \"Unknown Indie\" }",
    );
    fs::create_dir_all(steam.join("steamapps/common/Unknown Indie")).unwrap();
    // Art: old flat layout for Hollow Knight, new per-app folder for Celeste
    write(&steam.join("appcache/librarycache/367520_library_600x900.jpg"), "jpg");
    write(&steam.join("appcache/librarycache/504230/abc123/library_600x900.jpg"), "jpg");

    // Saves
    write(&home.join("AppData/LocalLow/Team Cherry/Hollow Knight/user1.dat"), "hk1");
    write(&home.join("AppData/LocalLow/Team Cherry/Hollow Knight/user2.dat"), "hk2");
    write(&home.join("AppData/LocalLow/Team Cherry/Hollow Knight/ignore.txt"), "no");
    write(&steam.join("userdata/4242/504230/remote/0.celeste"), "c0");
    write(&steam.join("steamapps/common/Celeste/Saves/settings.celeste"), "cs");
    write(&home.join("AppData/Roaming/OldStudio/Old Game/save.sav"), "old");

    // Epic
    let program_data = root.join("ProgramData");
    let hades_dir = root.join("EpicGames/Hades");
    fs::create_dir_all(&hades_dir).unwrap();
    write(
        &program_data.join("Epic/EpicGamesLauncher/Data/Manifests/ABC.item"),
        &serde_json::json!({"DisplayName": "Hades", "InstallLocation": hades_dir, "AppName": "Min", "CatalogNamespace": "ns"}).to_string(),
    );
    write(&home.join("Documents/Saved Games/Hades/Profile1.sav"), "h");

    // GOG copy of Celeste elsewhere (registry) – same manifest key as Steam copy
    let gog_dir = root.join("GOG Games/Celeste");
    fs::create_dir_all(&gog_dir).unwrap();

    // Non-standard install found by folder scan
    let drive = root.join("E");
    write(&drive.join("Games/Weird Install/savedata/slot.bin"), "w");

    let mut platform = FakePlatform::default();
    platform.ctx = PathContext {
        home: Some(home.clone()),
        app_data: Some(home.join("AppData/Roaming")),
        local_app_data: Some(home.join("AppData/Local")),
        documents: Some(home.join("Documents")),
        program_data: Some(program_data),
        ..Default::default()
    };
    platform.set_str(Hive::CurrentUser, r"Software\Valve\Steam", "SteamPath", &steam.to_string_lossy());
    platform.add_subkey(Hive::LocalMachine, r"SOFTWARE\WOW6432Node\GOG.com\Games", "1497767434");
    platform.set_str(Hive::LocalMachine, r"SOFTWARE\WOW6432Node\GOG.com\Games\1497767434", "gameName", "Celeste");
    platform.set_str(Hive::LocalMachine, r"SOFTWARE\WOW6432Node\GOG.com\Games\1497767434", "path", &gog_dir.to_string_lossy());
    platform.drives = vec![drive];

    Fixture { _dir: dir, root, platform, manifest: Manifest::from_ludusavi_yaml(YAML).unwrap() }
}

#[test]
fn vdf_parses_libraryfolders() {
    let v = vdf::parse(r#""libraryfolders" { "0" { "path" "C:\\Steam" } "1" { "path" "D:\\Lib" } } "#).unwrap();
    let lf = v.get("libraryfolders").unwrap();
    assert_eq!(lf.get("1").and_then(|e| e.get("path")).and_then(|p| p.as_str()), Some(r"D:\Lib"));
    // Old format: "LibraryFolders" { "1" "D:\\Lib" }
    let old = vdf::parse(r#""LibraryFolders" { "TimeNextStatsReport" "1" "1" "D:\\Lib" }"#).unwrap();
    assert_eq!(old.get("LibraryFolders").unwrap().get("1").unwrap().as_str(), Some(r"D:\Lib"));
}

#[test]
fn steam_detects_appmanifest_and_art_both_layouts() {
    let f = fixture();
    let idx = ManifestIndex::new(&f.manifest);
    let games = steam::detect(&f.platform, &idx);
    let mut titles: Vec<_> = games.iter().map(|g| g.title.as_str()).collect();
    titles.sort();
    assert_eq!(titles, vec!["Celeste", "Hollow Knight", "Unknown Indie"]);
    let hk = games.iter().find(|g| g.title == "Hollow Knight").unwrap();
    assert_eq!(hk.key, "Hollow Knight");
    assert_eq!(hk.store, Store::Steam);
    assert_eq!(hk.store_id.as_deref(), Some("367520"));
    assert!(hk.install_dir.ends_with("D/SteamLibrary/steamapps/common/Hollow Knight"));
    assert!(hk.root.ends_with("Steam"));
    assert!(hk.art.as_ref().unwrap().ends_with("367520_library_600x900.jpg"));
    let celeste = games.iter().find(|g| g.title == "Celeste").unwrap();
    assert!(celeste.art.as_ref().unwrap().ends_with("abc123/library_600x900.jpg"));
    let unknown = games.iter().find(|g| g.title == "Unknown Indie").unwrap();
    assert_eq!(unknown.key, "steam:999");
}

#[test]
fn epic_item_parsed() {
    let f = fixture();
    let idx = ManifestIndex::new(&f.manifest);
    let games = epic::detect(&f.platform, &idx);
    assert_eq!(games.len(), 1);
    assert_eq!(games[0].key, "Hades");
    assert_eq!(games[0].store, Store::Epic);
    assert!(games[0].install_dir.ends_with("EpicGames/Hades"));
}

#[test]
fn gog_registry_matched_by_id() {
    let f = fixture();
    let idx = ManifestIndex::new(&f.manifest);
    let games = gog::detect(&f.platform, &idx);
    assert_eq!(games.len(), 1);
    assert_eq!(games[0].key, "Celeste");
    assert_eq!(games[0].store, Store::Gog);
    assert_eq!(games[0].store_id.as_deref(), Some("1497767434"));
}

#[test]
fn folder_scan_matches_nonstandard_install() {
    let f = fixture();
    let idx = ManifestIndex::new(&f.manifest);
    let games = folders::detect(&f.platform, &idx, &[]);
    assert_eq!(games.iter().map(|g| g.key.as_str()).collect::<Vec<_>>(), vec!["Weird Install"]);
    assert!(games[0].install_dir.ends_with("E/Games/Weird Install"));
    // An explicit extra root is scanned too.
    let extra = f.root.join("GOG Games");
    let games = folders::detect(&f.platform, &idx, &[extra]);
    assert!(games.iter().any(|g| g.key == "Celeste"));
}

#[test]
fn find_saves_resolves_globs_and_roots() {
    let f = fixture();
    let ctx = f.platform.ctx.clone();
    let hk = find_saves(&f.manifest.games["Hollow Knight"], &ctx);
    let mut rels: Vec<_> = hk.files.iter().map(|s| s.rel.as_str()).collect();
    rels.sort();
    assert_eq!(rels, vec!["user1.dat", "user2.dat"]);
    assert_eq!(hk.roots.len(), 1);
    assert_eq!(hk.roots[0].template, "<home>/AppData/LocalLow/Team Cherry/Hollow Knight");

    let steam = f.root.join("Steam");
    let gctx = ctx.for_game(Some(steam.clone()), Some(steam.join("steamapps/common/Celeste")));
    let c = find_saves(&f.manifest.games["Celeste"], &gctx);
    let mut rels: Vec<_> = c.files.iter().map(|s| (c.roots[s.root].template.as_str(), s.rel.as_str())).collect();
    rels.sort();
    assert_eq!(rels, vec![("<base>/Saves", "settings.celeste"), ("<root>/userdata", "4242/504230/remote/0.celeste")]);
    assert!(c.files.iter().all(|s| s.size == 2));
}

#[test]
fn saves_only_finds_uninstalled_game() {
    let f = fixture();
    let skip: HashSet<String> = ["Hollow Knight".to_string(), "Hades".to_string()].into();
    let found = detect_saves_only(&f.manifest, &f.platform.ctx, &skip);
    assert_eq!(found.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>(), vec!["Old Game"]);
    assert_eq!(found[0].1.files.len(), 1);
}

#[test]
fn detect_installed_dedupes_and_prefers_launchers() {
    let f = fixture();
    let idx = ManifestIndex::new(&f.manifest);
    let games = detect_installed(&f.platform, &idx, &[f.root.join("GOG Games")]);
    let keys: Vec<_> = games.iter().map(|g| g.key.as_str()).collect();
    // One tile per game: Steam copy of Celeste wins over GOG and folder-scan copies.
    assert_eq!(keys.iter().filter(|k| **k == "Celeste").count(), 1);
    assert_eq!(games.iter().find(|g| g.key == "Celeste").unwrap().store, Store::Steam);
    assert!(keys.contains(&"Weird Install"));
    assert!(keys.contains(&"Hades"));
    assert!(!keys.iter().any(|k| k.contains("228980")));
}

#[test]
fn steam_last_played_takes_newest_user() {
    let dir = tempfile::tempdir().unwrap();
    let steam = dir.path();
    let conf = |ts: &str| {
        format!(
            "\"UserLocalConfigStore\"\n{{\n\t\"Software\"\n\t{{\n\t\t\"valve\"\n\t\t{{\n\t\t\t\"Steam\"\n\t\t\t{{\n\t\t\t\t\"apps\"\n\t\t\t\t{{\n\t\t\t\t\t\"1245620\"\n\t\t\t\t\t{{\n\t\t\t\t\t\t\"LastPlayed\"\t\t\"{ts}\"\n\t\t\t\t\t}}\n\t\t\t\t}}\n\t\t\t}}\n\t\t}}\n\t}}\n}}\n"
        )
    };
    write(&steam.join("userdata/111/config/localconfig.vdf"), &conf("1700000000"));
    write(&steam.join("userdata/222/config/localconfig.vdf"), &conf("1800000000"));
    let t = steam::last_played(steam, "1245620").unwrap();
    assert_eq!(t.timestamp(), 1_800_000_000);
    assert!(steam::last_played(steam, "999").is_none());
    assert!(steam::last_played(&steam.join("missing"), "1245620").is_none());
}
