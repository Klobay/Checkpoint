use super::*;
use chrono::Duration;
use std::fs;

struct Tree {
    _dir: tempfile::TempDir,
    root: PathBuf,
}

impl Tree {
    fn new() -> Tree {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        for d in ["home/Documents/My Games", "home/Saved Games", "home/AppData/Roaming", "home/AppData/Local", "home/AppData/LocalLow"] {
            fs::create_dir_all(root.join(d)).unwrap();
        }
        Tree { _dir: dir, root }
    }
    fn p(&self, rel: &str) -> PathBuf {
        self.root.join(rel)
    }
    fn ctx(&self) -> PathContext {
        PathContext {
            home: Some(self.p("home")),
            documents: Some(self.p("home/Documents")),
            app_data: Some(self.p("home/AppData/Roaming")),
            local_app_data: Some(self.p("home/AppData/Local")),
            ..Default::default()
        }
    }
    fn search(&self) -> Vec<PathBuf> {
        search_folders(&self.ctx())
    }
    /// A file written now.
    fn new_file(&self, rel: &str) {
        let p = self.p(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, "x").unwrap();
    }
    /// A file last changed a day ago.
    fn old_file(&self, rel: &str) {
        self.new_file(rel);
        let t = filetime::FileTime::from_unix_time((Utc::now() - Duration::days(1)).timestamp(), 0);
        filetime::set_file_mtime(self.p(rel), t).unwrap();
    }
}

fn window() -> (DateTime<Utc>, DateTime<Utc>) {
    (Utc::now() - Duration::seconds(60), Utc::now())
}

fn names(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

#[test]
fn search_folders_are_the_usual_save_places() {
    let t = Tree::new();
    let want: Vec<PathBuf> = ["home/Documents", "home/Documents/My Games", "home/Saved Games", "home/AppData/Roaming", "home/AppData/Local", "home/AppData/LocalLow"]
        .iter()
        .map(|r| t.p(r))
        .collect();
    assert_eq!(t.search(), want);
}

#[test]
fn matches_folders_named_like_the_game() {
    let t = Tree::new();
    t.old_file("home/AppData/Roaming/Hollow Knight/user1.dat");
    t.old_file("home/AppData/LocalLow/Team Cherry/Hollow Knight/x.dat");
    t.old_file("home/AppData/LocalLow/Team Cherry/Other/x.dat");
    let mut got = by_name(&t.search(), &names(&["Hollow Knight"]));
    got.sort();
    assert_eq!(got, vec![t.p("home/AppData/LocalLow/Team Cherry/Hollow Knight"), t.p("home/AppData/Roaming/Hollow Knight")]);
}

#[test]
fn matches_program_names() {
    let t = Tree::new();
    t.old_file("games/MyGame/MyGame.exe");
    t.old_file("games/MyGame/UnityCrashHandler64.exe");
    t.old_file("home/Documents/My Games/MyGame/s.sav");
    t.old_file("home/Documents/UnityCrashHandler64/x.txt");
    let progs = program_names(&t.p("games/MyGame"));
    assert_eq!(progs, names(&["MyGame"]));
    assert_eq!(by_name(&t.search(), &progs), vec![t.p("home/Documents/My Games/MyGame")]);
}

#[test]
fn ignores_noise_only_and_empty_folders() {
    let t = Tree::new();
    t.old_file("home/AppData/Local/Hollow Knight/logs/a.log");
    fs::create_dir_all(t.p("home/AppData/Roaming/Hollow Knight")).unwrap();
    assert!(by_name(&t.search(), &names(&["Hollow Knight"])).is_empty());
}

#[test]
fn finds_what_changed_during_play() {
    let t = Tree::new();
    t.old_file("home/AppData/LocalLow/Studio/Game/old.sav");
    t.new_file("home/AppData/LocalLow/Studio/Game/new.sav");
    t.old_file("home/AppData/Roaming/Other/x.cfg");
    let (start, end) = window();
    assert_eq!(changed_during(&t.search(), None, start, end), vec![t.p("home/AppData/LocalLow/Studio/Game")]);
}

#[test]
fn groups_by_first_folder_and_picks_the_deepest_common_folder() {
    let t = Tree::new();
    t.new_file("home/AppData/LocalLow/Studio/Game/saves/a.sav");
    t.new_file("home/AppData/LocalLow/Studio/Game/saves/b.sav");
    let (start, end) = window();
    assert_eq!(changed_during(&t.search(), None, start, end), vec![t.p("home/AppData/LocalLow/Studio/Game/saves")]);
}

#[test]
fn install_folder_counts_but_never_whole() {
    let t = Tree::new();
    t.new_file("games/G/Saves/a.sav");
    t.new_file("games/G/settings.ini");
    let (start, end) = window();
    let install = t.p("games/G");
    // A loose file in the install folder is ignored, like one loose in Documents.
    assert_eq!(changed_during(&t.search(), Some(&install), start, end), vec![t.p("games/G/Saves")]);
    // Changes in two folders of the install would mean the whole install folder: never suggested.
    t.new_file("games/G/Config/b.ini");
    assert!(changed_during(&t.search(), Some(&install), start, end).is_empty());
}

#[test]
fn never_suggests_a_search_folder() {
    let t = Tree::new();
    t.new_file("home/Documents/a.sav");
    t.new_file("home/Documents/My Games/b.sav");
    let (start, end) = window();
    assert!(changed_during(&t.search(), None, start, end).is_empty());
}

#[test]
fn noise_changes_are_ignored() {
    let t = Tree::new();
    t.new_file("home/AppData/Local/Game/ShaderCache/x.bin");
    t.new_file("home/AppData/Local/CrashDumps/g.dmp");
    t.new_file("home/AppData/Local/Game/game.log");
    t.new_file("home/AppData/Local/Temp/x/y.sav");
    t.new_file("home/AppData/Local/Google/Chrome/data.sav");
    let (start, end) = window();
    assert!(changed_during(&t.search(), None, start, end).is_empty());
}

#[test]
fn keeps_the_three_busiest() {
    let t = Tree::new();
    for (game, n) in [("A", 1), ("B", 2), ("C", 3), ("D", 4)] {
        for i in 0..n {
            t.new_file(&format!("home/AppData/Roaming/{game}/s{i}.sav"));
        }
    }
    let (start, end) = window();
    let got = changed_during(&t.search(), None, start, end);
    assert_eq!(got, vec![t.p("home/AppData/Roaming/D"), t.p("home/AppData/Roaming/C"), t.p("home/AppData/Roaming/B")]);
}

#[test]
fn noise_rules() {
    assert!(is_noise(Path::new("Game/logs/x.txt")));
    assert!(is_noise(Path::new("Game/x.LOG")));
    assert!(is_noise(Path::new("Packages/Microsoft.X/LocalState/a.sav")));
    assert!(!is_noise(Path::new("Microsoft Flight Simulator/a.sav")));
    assert!(!is_noise(Path::new("Studio/Game/saves/a.sav")));
}
