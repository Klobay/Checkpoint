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
Assassin's Creed Odyssey:
  files:
    "<root>/savegames/<storeUserId>/5059":
      tags: [save]
  installDir:
    Assassins Creed Odyssey: {}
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
        "\"AppState\"\n{\n\t\"appid\"\t\t\"367520\"\n\t\"name\"\t\t\"Hollow Knight\"\n\t\"StateFlags\"\t\t\"4\"\n\t\"installdir\"\t\t\"Hollow Knight\"\n}\n",
    );
    write(&lib2.join("steamapps/common/Hollow Knight/hollow_knight.exe"), "exe");
    write(
        &steam.join("steamapps/appmanifest_504230.acf"),
        "\"AppState\" { \"appid\" \"504230\" \"name\" \"Celeste\" \"installdir\" \"Celeste\" }",
    );
    write(&steam.join("steamapps/common/Celeste/Celeste.exe"), "exe");
    write(
        &steam.join("steamapps/appmanifest_228980.acf"),
        "\"AppState\" { \"appid\" \"228980\" \"name\" \"Steamworks Common Redistributables\" \"installdir\" \"Steamworks Shared\" }",
    );
    write(
        &steam.join("steamapps/appmanifest_999.acf"),
        "\"AppState\" { \"appid\" \"999\" \"name\" \"Unknown Indie\" \"installdir\" \"Unknown Indie\" }",
    );
    write(&steam.join("steamapps/common/Unknown Indie/bin/x64/indie.exe"), "exe");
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
    write(&hades_dir.join("x64/Hades.exe"), "exe");
    write(
        &program_data.join("Epic/EpicGamesLauncher/Data/Manifests/ABC.item"),
        &serde_json::json!({"DisplayName": "Hades", "InstallLocation": hades_dir, "AppName": "Min", "CatalogNamespace": "ns"}).to_string(),
    );
    write(&home.join("Documents/Saved Games/Hades/Profile1.sav"), "h");

    // GOG copy of Celeste elsewhere (registry) – same manifest key as Steam copy
    let gog_dir = root.join("GOG Games/Celeste");
    write(&gog_dir.join("Celeste.exe"), "exe");

    // Non-standard install found by folder scan
    let drive = root.join("E");
    write(&drive.join("Games/Weird Install/savedata/slot.bin"), "w");
    write(&drive.join("Games/Weird Install/Engine/Binaries/Win64/Weird-Win64-Shipping.exe"), "exe");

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

fn idx(f: &Fixture) -> ManifestIndex {
    ManifestIndex::new(&f.manifest)
}

#[test]
fn leftover_folder_is_not_installed() {
    let f = fixture();
    // A folder that only holds saves, logs and an uninstaller is what an uninstall leaves behind.
    let left = f.root.join("E/Games/Old Game");
    write(&left.join("save.sav"), "s");
    write(&left.join("unins000.exe"), "u");
    write(&left.join("_CommonRedist/vcredist_x64.exe"), "r");
    write(&left.join("UnityCrashHandler64.exe"), "c");
    assert!(!has_program(&left));
    let games = folders::detect(&f.platform, &idx(&f), &[]);
    assert!(!games.iter().any(|g| g.key == "Old Game"));
    // Epic entry pointing at an emptied folder.
    let pd = f.platform.ctx.program_data.clone().unwrap();
    let empty = f.root.join("EpicGames/OldGame");
    fs::create_dir_all(&empty).unwrap();
    write(
        &pd.join("Epic/EpicGamesLauncher/Data/Manifests/OLD.item"),
        &serde_json::json!({"DisplayName": "Old Game", "InstallLocation": empty, "AppName": "Old"}).to_string(),
    );
    assert!(!epic::detect(&f.platform, &idx(&f)).iter().any(|g| g.title == "Old Game"));
}

#[test]
fn game_with_exe_in_binaries_counts_installed() {
    let f = fixture();
    assert!(has_program(&f.root.join("E/Games/Weird Install")));
    assert!(has_program(&f.root.join("Steam/steamapps/common/Unknown Indie")));
}

#[test]
fn steam_requires_fully_installed_flag() {
    let f = fixture();
    let steam = f.root.join("Steam");
    write(
        &steam.join("steamapps/appmanifest_1145360.acf"),
        "\"AppState\" { \"appid\" \"1145360\" \"name\" \"Hades\" \"StateFlags\" \"1026\" \"installdir\" \"Hades\" }",
    );
    write(&steam.join("steamapps/common/Hades/Hades.exe"), "exe");
    // Soundtrack: fully installed but no program.
    write(
        &steam.join("steamapps/appmanifest_5555.acf"),
        "\"AppState\" { \"appid\" \"5555\" \"name\" \"Celeste Soundtrack\" \"StateFlags\" \"4\" \"installdir\" \"Celeste OST\" }",
    );
    write(&steam.join("steamapps/common/Celeste OST/01.mp3"), "mp3");
    // Manifest whose folder is gone.
    write(
        &steam.join("steamapps/appmanifest_6666.acf"),
        "\"AppState\" { \"appid\" \"6666\" \"name\" \"Gone\" \"StateFlags\" \"4\" \"installdir\" \"Gone\" }",
    );
    let titles: Vec<_> = steam::detect(&f.platform, &idx(&f)).into_iter().map(|g| g.title).collect();
    assert!(!titles.contains(&"Hades".to_string()));
    assert!(!titles.contains(&"Celeste Soundtrack".to_string()));
    assert!(!titles.contains(&"Gone".to_string()));
}

#[test]
fn steam_update_pending_still_installed() {
    let f = fixture();
    let steam = f.root.join("Steam");
    write(
        &steam.join("steamapps/appmanifest_1145360.acf"),
        "\"AppState\" { \"appid\" \"1145360\" \"name\" \"Hades\" \"StateFlags\" \"6\" \"installdir\" \"Hades\" }",
    );
    write(&steam.join("steamapps/common/Hades/Hades.exe"), "exe");
    assert!(steam::detect(&f.platform, &idx(&f)).iter().any(|g| g.title == "Hades"));
}

#[test]
fn folder_scan_labels_launcher_by_path() {
    use std::path::Path;
    assert_eq!(store_for_path(Path::new("D:/SteamLibrary/steamapps/common/Hades")), Store::Steam);
    assert_eq!(store_for_path(Path::new(r"C:\Program Files\Epic Games\Hades")), Store::Epic);
    assert_eq!(store_for_path(Path::new("C:/GOG Games/Celeste")), Store::Gog);
    assert_eq!(store_for_path(Path::new("C:/Program Files/EA Games/FIFA 23")), Store::Ea);
    assert_eq!(store_for_path(Path::new("C:/Program Files (x86)/Origin Games/Battlefield 1")), Store::Ea);
    assert_eq!(store_for_path(Path::new("C:/Program Files (x86)/Ubisoft/Ubisoft Game Launcher/games/AC")), Store::Ubisoft);
    assert_eq!(store_for_path(Path::new("E:/XboxGames/Forza/Content")), Store::Xbox);
    assert_eq!(store_for_path(Path::new("E:/Games/Weird Install")), Store::Other);

    let f = fixture();
    let ea = f.root.join("E/Program Files/EA Games/Weird Install");
    write(&ea.join("game.exe"), "exe");
    // The plain Games copy is removed so the EA copy is the one found.
    fs::remove_dir_all(f.root.join("E/Games/Weird Install")).unwrap();
    let games = folders::detect(&f.platform, &idx(&f), &[]);
    let w = games.iter().find(|g| g.key == "Weird Install").unwrap();
    assert_eq!(w.store, Store::Ea);
}

#[test]
fn uninstall_matches_by_display_name() {
    let mut f = fixture();
    let dir = f.root.join("E/Somewhere/OG");
    write(&dir.join("og.exe"), "exe");
    let key = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";
    f.platform.add_subkey(Hive::LocalMachine, key, "{OG}");
    let sub = format!(r"{key}\{{OG}}");
    f.platform.set_str(Hive::LocalMachine, &sub, "DisplayName", "Old Game™");
    f.platform.set_str(Hive::LocalMachine, &sub, "InstallLocation", &format!("{}\\", dir.to_string_lossy()));
    f.platform.set_str(Hive::LocalMachine, &sub, "Publisher", "Electronic Arts");
    let games = uninstall::detect(&f.platform, &idx(&f));
    assert_eq!(games.len(), 1);
    assert_eq!(games[0].key, "Old Game");
    assert_eq!(games[0].store, Store::Ea);
}

#[test]
fn ubisoft_registry_install_found() {
    let mut f = fixture();
    let launcher = f.root.join("Ubisoft Game Launcher");
    let dir = launcher.join("games/Assassin's Creed Odyssey");
    write(&dir.join("ACOdyssey.exe"), "exe");
    let base = r"SOFTWARE\WOW6432Node\Ubisoft\Launcher";
    f.platform.set_str(Hive::LocalMachine, base, "InstallDir", &format!("{}/", launcher.to_string_lossy()));
    f.platform.add_subkey(Hive::LocalMachine, &format!(r"{base}\Installs"), "5059");
    f.platform.set_str(Hive::LocalMachine, &format!(r"{base}\Installs\5059"), "InstallDir", &format!("{}/", dir.to_string_lossy()));
    let games = ubisoft::detect(&f.platform, &idx(&f));
    assert_eq!(games.len(), 1);
    assert_eq!(games[0].key, "Assassin's Creed Odyssey");
    assert_eq!(games[0].store, Store::Ubisoft);
    assert_eq!(games[0].store_id.as_deref(), Some("5059"));
    assert_eq!(games[0].root, launcher);
}

#[test]
fn scan_adds_folders_steam_cloud_lists() {
    let f = fixture();
    let steam = f.root.join("Steam");
    let local = f.platform.ctx.local_app_data.clone().unwrap();
    write(
        &steam.join("steamapps/appmanifest_1145360.acf"),
        "\"AppState\" { \"appid\" \"1145360\" \"name\" \"Hades\" \"StateFlags\" \"4\" \"installdir\" \"Hades\" }",
    );
    write(&steam.join("steamapps/common/Hades/Hades.exe"), "exe");
    write(
        &steam.join("userdata/77/1145360/remotecache.vdf"),
        "\"1145360\" { \"ChangeNumber\" \"3\" \"%WinAppDataLocal%Supergiant/Hades/Profile1.sav\" { \"root\" \"3\" } }",
    );
    write(&local.join("Supergiant/Hades/Profile1.sav"), "save");
    let m = &f.manifest;
    let games = crate::library::scan(&f.platform, m, &ManifestIndex::new(m), &Default::default(), &[], &mut |_| {});
    let hades = games.iter().find(|g| g.info.title == "Hades").expect("Hades found");
    let root = hades.saves.roots.iter().find(|r| r.path == local.join("Supergiant/Hades")).expect("Steam Cloud folder added");
    assert_eq!(root.template, "<winLocalAppData>/Supergiant/Hades");
    assert!(hades.saves.files.iter().any(|f| f.rel == "Profile1.sav"));
}

#[test]
fn steam_hero_image_comes_from_the_library_cache_without_the_blurred_copy() {
    let dir = tempfile::tempdir().unwrap();
    let steam = dir.path();
    write(&steam.join("appcache/librarycache/367520_library_hero.jpg"), "jpg");
    write(&steam.join("appcache/librarycache/504230/abc123/library_hero_blur.jpg"), "jpg");
    write(&steam.join("appcache/librarycache/504230/def456/library_hero.jpg"), "jpg");
    assert!(steam::find_hero(steam, "367520").unwrap().ends_with("367520_library_hero.jpg"));
    assert!(steam::find_hero(steam, "504230").unwrap().ends_with("def456/library_hero.jpg"));
    assert!(steam::find_hero(steam, "1").is_none());
}

#[test]
fn steam_logo_comes_from_the_library_cache() {
    let dir = tempfile::tempdir().unwrap();
    let steam = dir.path();
    write(&steam.join("appcache/librarycache/367520_logo.png"), "png");
    write(&steam.join("appcache/librarycache/504230/abc123/logo.png"), "png");
    write(&steam.join("appcache/librarycache/504230/abc123/library_hero.jpg"), "jpg");
    assert!(steam::find_logo(steam, "367520").unwrap().ends_with("367520_logo.png"));
    assert!(steam::find_logo(steam, "504230").unwrap().ends_with("abc123/logo.png"));
    assert!(steam::find_logo(steam, "1").is_none());
}
