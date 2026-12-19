use super::*;
use crate::detect::SaveSet;
use std::fs;

fn touch(p: &Path) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, "x").unwrap();
}

struct Tree {
    _dir: tempfile::TempDir,
    root: PathBuf,
}

impl Tree {
    fn new() -> Tree {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        Tree { _dir: dir, root }
    }
    fn p(&self, rel: &str) -> PathBuf {
        self.root.join(rel)
    }
    fn bases(&self) -> Bases {
        let ctx = PathContext {
            home: Some(self.p("home")),
            documents: Some(self.p("home/Documents")),
            app_data: Some(self.p("home/AppData/Roaming")),
            local_app_data: Some(self.p("home/AppData/Local")),
            local_app_data_low: Some(self.p("home/AppData/LocalLow")),
            ..Default::default()
        };
        Bases::new(&ctx, Some(self.p("steam/userdata/1/70/remote")), Some(self.p("games/G")))
    }
}

fn file(name: &str, root: u32) -> CloudFile {
    CloudFile { name: name.into(), root }
}

const SAMPLE: &str = r#"
"70"
{
	"ChangeNumber"		"12"
	"ostype"		"-184"
	"Save/slot0.sav"
	{
		"root"		"0"
		"size"		"10"
	}
	"%WinAppDataLocal%Studio/Game/s.sav"
	{
		"root"		"3"
	}
}
"#;

#[test]
fn parses_file_entries() {
    assert_eq!(parse_remotecache(SAMPLE), vec![file("Save/slot0.sav", 0), file("%WinAppDataLocal%Studio/Game/s.sav", 3)]);
}

#[test]
fn root_zero_is_the_remote_folder() {
    let t = Tree::new();
    touch(&t.p("steam/userdata/1/70/remote/Save/slot0.sav"));
    let got = locate(&[file("Save/slot0.sav", 0)], &t.bases());
    assert_eq!(got.folders, vec![t.p("steam/userdata/1/70/remote/Save")]);
    assert!(got.ambiguous.is_empty());
}

#[test]
fn token_names_use_their_folder() {
    let t = Tree::new();
    touch(&t.p("home/Documents/My Games/G/a.sav"));
    let got = locate(&[file("%WinMyDocuments%My Games/G/a.sav", 2)], &t.bases());
    assert_eq!(got.folders, vec![t.p("home/Documents/My Games/G")]);
}

#[test]
fn untokened_names_try_each_base() {
    let t = Tree::new();
    touch(&t.p("home/AppData/Local/Studio/G/a.sav"));
    let got = locate(&[file("Studio/G/a.sav", 3)], &t.bases());
    assert_eq!(got.folders, vec![t.p("home/AppData/Local/Studio/G")]);
}

#[test]
fn found_in_two_places_is_ambiguous() {
    let t = Tree::new();
    touch(&t.p("home/Documents/Saves/a.sav"));
    touch(&t.p("games/G/Saves/a.sav"));
    let got = locate(&[file("Saves/a.sav", 1)], &t.bases());
    assert!(got.folders.is_empty());
    let mut amb = got.ambiguous.clone();
    amb.sort();
    let mut want = vec![t.p("home/Documents/Saves"), t.p("games/G/Saves")];
    want.sort();
    assert_eq!(amb, want);
}

#[test]
fn missing_files_are_ignored() {
    let t = Tree::new();
    let got = locate(&[file("Studio/G/a.sav", 3)], &t.bases());
    assert!(got.folders.is_empty() && got.ambiguous.is_empty());
}

#[test]
fn files_directly_in_a_base_are_skipped() {
    let t = Tree::new();
    touch(&t.p("home/Documents/a.sav"));
    let got = locate(&[file("%WinMyDocuments%a.sav", 2), file("a.sav", 2)], &t.bases());
    assert!(got.folders.is_empty() && got.ambiguous.is_empty(), "{got:?}");
}

#[test]
fn nested_folders_collapse() {
    let t = Tree::new();
    touch(&t.p("home/AppData/Local/G/a.sav"));
    touch(&t.p("home/AppData/Local/G/sub/b.sav"));
    let got = locate(&[file("%WinAppDataLocal%G/sub/b.sav", 3), file("%WinAppDataLocal%G/a.sav", 3)], &t.bases());
    assert_eq!(got.folders, vec![t.p("home/AppData/Local/G")]);
}

#[test]
fn reads_every_steam_user() {
    let t = Tree::new();
    let steam = t.p("steam");
    fs::create_dir_all(steam.join("userdata/1/70")).unwrap();
    fs::write(steam.join("userdata/1/70/remotecache.vdf"), SAMPLE).unwrap();
    touch(&t.p("steam/userdata/1/70/remote/Save/slot0.sav"));
    let ctx = PathContext { local_app_data: Some(t.p("home/AppData/Local")), ..Default::default() };
    touch(&t.p("home/AppData/Local/Studio/Game/s.sav"));
    let mut got = cloud_folders(&steam, 70, None, &ctx).folders;
    got.sort();
    assert_eq!(got, vec![t.p("home/AppData/Local/Studio/Game"), t.p("steam/userdata/1/70/remote/Save")]);
}

#[test]
fn adds_only_uncovered_folders() {
    let t = Tree::new();
    touch(&t.p("home/AppData/Local/Studio/G/a.sav"));
    touch(&t.p("home/AppData/Local/Other/b.sav"));
    let ctx = PathContext { local_app_data: Some(t.p("home/AppData/Local")), ..Default::default() };
    let mut set = SaveSet::default();
    set.add_dir("<winLocalAppData>/Studio", &t.p("home/AppData/Local/Studio"));
    let located = Located { folders: vec![t.p("home/AppData/Local/Studio/G"), t.p("home/AppData/Local/Other")], ambiguous: vec![] };
    add_cloud_folders(&mut set, &located, &ctx);
    assert_eq!(set.roots.len(), 2);
    assert_eq!(set.roots[1].template, "<winLocalAppData>/Other");
    assert_eq!(set.files.len(), 2);
}

#[test]
fn files_directly_in_the_remote_folder_use_it() {
    let t = Tree::new();
    touch(&t.p("steam/userdata/1/70/remote/slot0.sav"));
    let got = locate(&[file("slot0.sav", 0)], &t.bases());
    assert_eq!(got.folders, vec![t.p("steam/userdata/1/70/remote")]);
}
