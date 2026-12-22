//! One player's evening on real files, through every save feature in turn.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use checkpoint_core::archive::{ArchiveGame, ArchiveReader};
use checkpoint_core::autosave::{self, AutoAction};
use checkpoint_core::detect::SaveSet;
use checkpoint_core::paths::PathContext;
use checkpoint_core::platform::FakePlatform;
use checkpoint_core::vault::{BackupEntry, BackupKind, BackupRequest, Vault, MAIN_SLOT};
use checkpoint_core::{restore, second_place, switch};

const KEY: &str = "Hades";
type Files = BTreeMap<String, String>;

struct Pc {
    saves: PathBuf,
    ctx: PathContext,
    platform: FakePlatform,
}

impl Pc {
    fn new(root: &Path) -> Pc {
        let mut ctx = PathContext::default();
        ctx.app_data = Some(root.join("AppData"));
        let saves = root.join("AppData/Hades");
        fs::create_dir_all(&saves).unwrap();
        Pc { saves, ctx, platform: FakePlatform::default() }
    }

    fn play(&self, files: &[(&str, &str)]) {
        // File times are kept to the millisecond on some drives.
        std::thread::sleep(std::time::Duration::from_millis(10));
        for (name, text) in files {
            let p = self.saves.join(name);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, text).unwrap();
        }
    }

    fn live(&self) -> SaveSet {
        let mut s = SaveSet::default();
        s.add_dir("<winAppData>/Hades", &self.saves);
        s
    }

    fn folder(&self) -> Files {
        let mut out = Files::new();
        let mut todo = vec![self.saves.clone()];
        while let Some(dir) = todo.pop() {
            for e in fs::read_dir(dir).unwrap().flatten() {
                if e.path().is_dir() {
                    todo.push(e.path());
                } else {
                    let rel = e.path().strip_prefix(&self.saves).unwrap().to_string_lossy().replace('\\', "/");
                    out.insert(rel, fs::read_to_string(e.path()).unwrap());
                }
            }
        }
        out
    }

    fn back_up(&self, vault: &Vault, kind: BackupKind, while_playing: bool) -> BackupEntry {
        let saves = self.live();
        let request = BackupRequest {
            game: game(),
            saves: &saves,
            label: None,
            kind,
            machine: "PC".into(),
            store: "steam".into(),
            registry: None,
            slot: None,
            while_playing,
        };
        vault.backup_steady(request, &|| self.live(), &mut |_, _| {}).unwrap().expect("nothing writes meanwhile")
    }

    fn switch_to(&self, vault: &Vault, to: &str) {
        let live = self.live();
        let request = switch::SwitchRequest {
            game: game(),
            live: &live,
            ctx: &self.ctx,
            store: "steam".into(),
            machine: "PC".into(),
            registry: None,
            to: to.into(),
        };
        switch::switch(vault, &self.platform, request, &mut |_, _| {}).unwrap();
        autosave::settle(vault, KEY, &self.live()).unwrap();
    }

    fn restore(&self, vault: &Vault, entry: &BackupEntry) -> restore::RestoreOutcome {
        let plan = restore::plan(&entry.path, &self.ctx, &HashMap::new()).unwrap();
        let out = restore::apply(&plan, vault, &self.platform, true, &mut |_, _| {}).unwrap();
        assert_eq!(out.failed, None);
        out
    }
}

fn game() -> ArchiveGame {
    ArchiveGame { key: KEY.into(), title: KEY.into(), steam: Some(1145360), gog: None }
}

fn files(list: &[(&str, &str)]) -> Files {
    list.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
}

fn all_intact(vault: &Vault) {
    for e in vault.list().unwrap() {
        ArchiveReader::open(&e.path).unwrap().verify().unwrap();
    }
}

#[test]
fn an_evening_with_every_save_feature() {
    let dir = tempfile::tempdir().unwrap();
    let pc = Pc::new(&dir.path().join("pc"));
    let vault = Vault::open(&dir.path().join("Backups")).unwrap();
    let second = dir.path().join("Drive E/Checkpoint backups");
    fs::create_dir_all(second.parent().unwrap()).unwrap();

    // Back up the first run.
    let run1 = [("profile.sav", "run 1, room 3"), ("maps/one.map", "seen")];
    pc.play(&run1);
    let first = pc.back_up(&vault, BackupKind::Manual, false);
    vault.set_label(&first.id, Some("Before the boss".into())).unwrap();
    vault.set_pinned(&first.id, true).unwrap();

    // A second save, started from a copy, then played: switching keeps both apart.
    let other = vault.create_slot(KEY, "Second run").unwrap();
    let copy = vault
        .backup(
            BackupRequest {
                game: game(),
                saves: &pc.live(),
                label: None,
                kind: BackupKind::Manual,
                machine: "PC".into(),
                store: "steam".into(),
                registry: None,
                slot: Some(other.id.clone()),
                while_playing: false,
            },
            &mut |_, _| {},
        )
        .unwrap();
    assert_eq!(copy.slot, other.id);
    pc.switch_to(&vault, &other.id);
    vault.mark_played(KEY).unwrap();
    pc.play(&[("profile.sav", "run 2, room 1"), ("extra.sav", "only in run 2")]);
    assert_eq!(autosave::decide(&vault, KEY, &pc.live(), true).unwrap(), AutoAction::Backup);

    // Backed up while playing, a few times; only the newest few stay.
    for room in 2..9 {
        pc.play(&[("profile.sav", &format!("run 2, room {room}"))]);
        pc.back_up(&vault, BackupKind::Scheduled, true);
        vault.apply_retention(KEY, 5).unwrap();
    }
    let playing = |v: &Vault| v.list().unwrap().into_iter().filter(|e| e.while_playing).count();
    assert_eq!(playing(&vault), 4);

    // The game closes with nothing newer: its last state isn't one of the short-lived ones.
    vault.keep_last_of_session(KEY).unwrap();
    assert_eq!(playing(&vault), 3);
    let run2 = files(&[("profile.sav", "run 2, room 8"), ("extra.sav", "only in run 2"), ("maps/one.map", "seen")]);
    assert_eq!(pc.folder(), run2);

    // Back to the first run: exactly its files. And back again.
    pc.switch_to(&vault, MAIN_SLOT);
    assert_eq!(pc.folder(), files(&run1));
    assert_eq!(autosave::decide(&vault, KEY, &pc.live(), false).unwrap(), AutoAction::Nothing);
    pc.switch_to(&vault, &other.id);
    assert_eq!(pc.folder(), run2);

    // Restore an older backup, then undo it.
    let older = vault.list().unwrap().into_iter().filter(|e| e.while_playing).last().unwrap();
    let restored = pc.restore(&vault, &older);
    assert_eq!(pc.folder()["profile.sav"], "run 2, room 5");
    restore::undo(&restored, &vault, &pc.platform).unwrap();
    assert_eq!(pc.folder(), run2);

    // Everything is copied to the second place.
    let report = second_place::sync(&vault, &second, 5, &mut |_, _| true).unwrap();
    assert_eq!((report.copied, report.failed), (vault.list().unwrap().len(), 0));
    all_intact(&vault);

    // The first drive breaks. Another PC opens the second place and goes on.
    fs::remove_dir_all(&vault.root).unwrap();
    let laptop = Pc::new(&dir.path().join("laptop"));
    let there = Vault::open(&second).unwrap();
    all_intact(&there);
    let state = there.slots(KEY).unwrap();
    assert_eq!(state.active, other.id);
    assert_eq!(state.slots.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Main save", "Second run"]);
    let kept = there.get(&first.id).unwrap();
    assert_eq!((kept.label.as_deref(), kept.pinned), (Some("Before the boss"), true));

    laptop.restore(&there, &there.latest_in_slot(KEY, &other.id).unwrap().unwrap());
    assert_eq!(laptop.folder(), run2);
    laptop.switch_to(&there, MAIN_SLOT);
    assert_eq!(laptop.folder(), files(&run1));
}

#[test]
fn backups_cleaning_up_and_copying_at_the_same_time_lose_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("Backups");
    let second = dir.path().join("Second");
    Vault::open(&root).unwrap();
    std::thread::scope(|s| {
        for n in 0..4 {
            let pc = Pc::new(&dir.path().join(format!("pc{n}")));
            let root = &root;
            s.spawn(move || {
                for i in 0..6 {
                    pc.play(&[("profile.sav", &format!("{n}-{i}")), ("shared.map", "the same everywhere")]);
                    let e = pc.back_up(&Vault::open(root).unwrap(), BackupKind::Manual, false);
                    Vault::open(root).unwrap().set_label(&e.id, Some(format!("{n}-{i}"))).unwrap();
                }
            });
        }
        s.spawn(|| {
            for _ in 0..12 {
                Vault::open(&root).unwrap().gc().unwrap();
            }
        });
        s.spawn(|| {
            for _ in 0..6 {
                second_place::sync(&Vault::open(&root).unwrap(), &second, 5, &mut |_, _| true).unwrap();
            }
        });
    });
    let vault = Vault::open(&root).unwrap();
    let mut labels: Vec<String> = vault.list().unwrap().into_iter().filter_map(|e| e.label).collect();
    labels.sort();
    let mut expected: Vec<String> = (0..4).flat_map(|n| (0..6).map(move |i| format!("{n}-{i}"))).collect();
    expected.sort();
    assert_eq!(labels, expected);
    all_intact(&vault);
    second_place::sync(&vault, &second, 5, &mut |_, _| true).unwrap();
    let there = Vault::open(&second).unwrap();
    assert_eq!(there.list().unwrap().len(), 24);
    all_intact(&there);
}
