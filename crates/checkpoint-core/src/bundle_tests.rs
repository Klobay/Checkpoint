use std::fs;

use super::*;
use crate::archive::{write_archive, ArchiveGame, ArchiveMeta, ArchiveReader, ArchiveSource};
use crate::detect::SaveSet;

fn archive(dir: &std::path::Path, key: &str, title: &str, content: &str) -> std::path::PathBuf {
    let src = dir.join(format!("src-{}", crate::vault::slug(key)));
    fs::create_dir_all(&src).unwrap();
    fs::write(src.join("save.sav"), content).unwrap();
    let mut saves = SaveSet::default();
    saves.add_dir("<winAppData>/Game", &src);
    let dest = dir.join(format!("{}.checkpoint", crate::vault::slug(key)));
    write_archive(
        &dest,
        ArchiveMeta {
            game: ArchiveGame { key: key.into(), title: title.into(), steam: None, gog: None },
            label: None,
            source: ArchiveSource { machine: "PC".into(), store: "steam".into() },
            registry: None,
            kind: Some("manual".into()),
            fingerprint: None,
            slot: None,
            slot_name: None,
            while_playing: false,
        },
        &saves,
        &mut |_, _| {},
    )
    .unwrap();
    dest
}

#[test]
fn bundle_roundtrip_lists_games_and_settings() {
    let dir = tempfile::tempdir().unwrap();
    let a = archive(dir.path(), "Hades", "Hades", "h");
    let b = archive(dir.path(), "Celeste", "Celeste", "c");
    let dest = dir.path().join("out/Checkpoint backup.checkpoint");
    let info = write_bundle(&dest, "PC", &[a, b], Some(br#"{"format":1}"#)).unwrap();
    assert_eq!(info.games.len(), 2);
    assert!(dest.is_file());
    assert!(!dest.with_extension("checkpoint.partial").exists());

    let read = read_bundle(&dest).unwrap();
    assert_eq!(read.games.iter().map(|g| g.title.as_str()).collect::<Vec<_>>(), vec!["Hades", "Celeste"]);
    assert!(read.has_settings);
    assert_eq!(read_settings(&dest).unwrap().unwrap(), br#"{"format":1}"#.to_vec());

    let out = dir.path().join("extracted.checkpoint");
    extract_game(&dest, &read.games[1].file, &out).unwrap();
    let r = ArchiveReader::open(&out).unwrap();
    assert_eq!(r.manifest.game.key, "Celeste");
}

#[test]
fn bundle_names_are_unique() {
    let dir = tempfile::tempdir().unwrap();
    let a = archive(dir.path(), "Doom", "Doom", "1");
    let b = archive(dir.path(), "Doom (1993)", "Doom", "2");
    let dest = dir.path().join("b.checkpoint");
    let info = write_bundle(&dest, "PC", &[a, b], None).unwrap();
    assert_ne!(info.games[0].file, info.games[1].file);
    assert!(!info.has_settings);
}

#[test]
fn open_detects_bundle_vs_single() {
    let dir = tempfile::tempdir().unwrap();
    let a = archive(dir.path(), "Hades", "Hades", "h");
    let dest = dir.path().join("b.checkpoint");
    write_bundle(&dest, "PC", &[a.clone()], None).unwrap();
    assert!(is_bundle(&dest));
    assert!(!is_bundle(&a));
    assert!(!is_bundle(&dir.path().join("missing.checkpoint")));
    // Entry names from the file itself are never trusted for paths outside the bundle.
    assert!(extract_game(&dest, "../evil.checkpoint", &dir.path().join("x")).is_err());
}

#[test]
fn bundle_needs_at_least_one_game_or_settings() {
    let dir = tempfile::tempdir().unwrap();
    assert!(write_bundle(&dir.path().join("e.checkpoint"), "PC", &[], None).is_err());
}

#[test]
fn bundle_of_history_versions_opens_without_the_history() {
    let dir = tempfile::tempdir().unwrap();
    let vault = crate::vault::Vault::open(&dir.path().join("Vault")).unwrap();
    let src = dir.path().join("src");
    fs::create_dir_all(&src).unwrap();
    fs::write(src.join("save.sav"), "in the history").unwrap();
    let mut saves = SaveSet::default();
    saves.add_dir("<winAppData>/Game", &src);
    let e = vault
        .backup(
            crate::vault::BackupRequest {
                game: ArchiveGame { key: "Hades".into(), title: "Hades".into(), steam: None, gog: None },
                saves: &saves,
                label: None,
                kind: crate::vault::BackupKind::Manual,
                machine: "PC".into(),
                store: "epic".into(),
                registry: None,
                slot: None,
                while_playing: false,
            },
            &mut |_, _| {},
        )
        .unwrap();
    let dest = dir.path().join("usb/Checkpoint backup.checkpoint");
    let info = write_bundle(&dest, "PC", &[e.path.clone()], None).unwrap();
    fs::remove_dir_all(dir.path().join("Vault")).unwrap();
    let out = dir.path().join("restore/hades.checkpoint");
    extract_game(&dest, &info.games[0].file, &out).unwrap();
    let mut r = ArchiveReader::open(&out).unwrap();
    assert!(!r.is_stored());
    r.verify().unwrap();
}

#[test]
fn old_backup_files_are_pruned_to_the_newest_three() {
    let dir = tempfile::tempdir().unwrap();
    let names = [
        "Checkpoint backup 2026-12-01.checkpoint",
        "Checkpoint backup 2026-12-02.checkpoint",
        "Checkpoint backup 2026-12-02 (2).checkpoint",
        "Checkpoint backup 2026-12-03.checkpoint",
        "Checkpoint backup 2026-12-04.checkpoint",
        "My own copy.checkpoint",
        "Checkpoint backup notes.txt",
    ];
    for (i, n) in names.iter().enumerate() {
        let p = dir.path().join(n);
        fs::write(&p, "x").unwrap();
        let t = filetime::FileTime::from_unix_time(1_800_000_000 + i as i64 * 60, 0);
        filetime::set_file_mtime(&p, t).unwrap();
    }
    let removed = prune_backup_files(dir.path(), 3);
    assert_eq!(removed.len(), 2);
    let mut left: Vec<String> = fs::read_dir(dir.path()).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    left.sort();
    assert_eq!(
        left,
        vec![
            "Checkpoint backup 2026-12-02 (2).checkpoint",
            "Checkpoint backup 2026-12-03.checkpoint",
            "Checkpoint backup 2026-12-04.checkpoint",
            "Checkpoint backup notes.txt",
            "My own copy.checkpoint",
        ]
    );
}
