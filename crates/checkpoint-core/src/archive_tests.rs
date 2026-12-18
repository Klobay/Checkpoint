use std::fs;
use std::io::Write;

use super::*;
use crate::detect::SaveSet;

fn sample_saves(dir: &std::path::Path) -> SaveSet {
    let root = dir.join("AppData/Roaming/Studio/Game");
    fs::create_dir_all(root.join("slots")).unwrap();
    fs::write(root.join("slots/slot1.sav"), b"first save").unwrap();
    fs::write(root.join("settings.ini"), b"volume=3").unwrap();
    let mut s = SaveSet::default();
    s.add_dir("<winAppData>/Studio/Game", &root);
    s
}

fn meta() -> ArchiveMeta {
    ArchiveMeta {
        game: ArchiveGame { key: "Game".into(), title: "Game".into(), steam: Some(10), gog: None },
        label: Some("Before boss".into()),
        source: ArchiveSource { machine: "PC".into(), store: "steam".into() },
        registry: None,
        kind: None,
        fingerprint: None,
        slot: None,
        slot_name: None,
    }
}

#[test]
fn roundtrip_preserves_files_and_hashes() {
    let dir = tempfile::tempdir().unwrap();
    let saves = sample_saves(dir.path());
    let dest = dir.path().join("out.checkpoint");
    let mut calls = 0;
    let m = write_archive(&dest, meta(), &saves, &mut |_, _| calls += 1).unwrap();
    assert!(calls > 0);
    assert!(!dir.path().join("out.checkpoint.partial").exists());
    assert_eq!(m.format, FORMAT);
    assert_eq!(m.files.len(), 2);
    assert_eq!(m.roots[0].template, "<winAppData>/Studio/Game");

    let mut r = ArchiveReader::open(&dest).unwrap();
    assert_eq!(r.manifest, m);
    assert_eq!(r.manifest.label.as_deref(), Some("Before boss"));
    let slot = r.manifest.files.iter().find(|f| f.path == "slots/slot1.sav").unwrap().clone();
    assert_eq!(r.read_file(&slot).unwrap(), b"first save");
    let out = dir.path().join("restore/slot1.sav");
    r.extract_to(&slot, &out).unwrap();
    assert_eq!(fs::read(&out).unwrap(), b"first save");
    r.verify().unwrap();
}

fn craft(path: &std::path::Path, manifest: &serde_json::Value, entries: &[(&str, &[u8])]) {
    let f = fs::File::create(path).unwrap();
    let mut z = zip::ZipWriter::new(f);
    let opts = zip::write::SimpleFileOptions::default();
    for (name, data) in entries {
        z.start_file(*name, opts).unwrap();
        z.write_all(data).unwrap();
    }
    z.start_file("manifest.json", opts).unwrap();
    z.write_all(manifest.to_string().as_bytes()).unwrap();
    z.finish().unwrap();
}

fn manifest_with_path(p: &str, sha: &str) -> serde_json::Value {
    serde_json::json!({
        "format": 1, "app": "x", "created": "2026-01-01T00:00:00Z",
        "game": {"key": "G", "title": "G"}, "source": {"machine": "m", "store": "steam"},
        "roots": [{"template": "<winAppData>/G", "original": "C:/x"}],
        "files": [{"root": 0, "path": p, "size": 4, "modified": "2026-01-01T00:00:00Z", "sha256": sha}]
    })
}

#[test]
fn rejects_path_traversal_entries() {
    let dir = tempfile::tempdir().unwrap();
    for bad in ["../evil.txt", "a/../../evil.txt", "/etc/passwd", "C:/Windows/x", "\\\\server\\x", "a\\..\\..\\b"] {
        let p = dir.path().join("bad.checkpoint");
        craft(&p, &manifest_with_path(bad, "00"), &[(&format!("files/0/{bad}"), b"evil")]);
        assert!(ArchiveReader::open(&p).is_err(), "accepted {bad}");
    }
}

#[test]
fn detects_corruption_via_hash() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("c.checkpoint");
    craft(&p, &manifest_with_path("a.sav", &"0".repeat(64)), &[("files/0/a.sav", b"data")]);
    let mut r = ArchiveReader::open(&p).unwrap();
    assert!(r.verify().is_err());
    let f = r.manifest.files[0].clone();
    let out = dir.path().join("out/a.sav");
    assert!(r.extract_to(&f, &out).is_err());
    assert!(!out.exists(), "corrupt file must not be left at destination");
}

#[test]
fn rejects_non_checkpoint_files() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("x.checkpoint");
    fs::write(&p, b"not a zip").unwrap();
    assert!(ArchiveReader::open(&p).is_err());
    let mut future = manifest_with_path("a.sav", "00");
    future["format"] = 99.into();
    craft(&p, &future, &[]);
    assert!(ArchiveReader::open(&p).is_err());
}
