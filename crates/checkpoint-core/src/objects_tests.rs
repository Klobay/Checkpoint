use std::collections::HashSet;
use std::fs;
use std::io::Read;
use std::time::Duration;

use super::*;

fn read_all(store: &ObjectStore, hash: &str) -> Vec<u8> {
    let mut out = Vec::new();
    store.open(hash).unwrap().read_to_end(&mut out).unwrap();
    out
}

#[test]
fn same_content_is_stored_once() {
    let dir = tempfile::tempdir().unwrap();
    let store = ObjectStore::new(dir.path().join("objects"));
    fs::write(dir.path().join("a.sav"), b"hello world").unwrap();
    fs::write(dir.path().join("b.sav"), b"hello world").unwrap();
    let (h1, n1) = store.put_file(&dir.path().join("a.sav")).unwrap();
    let (h2, _) = store.put_file(&dir.path().join("b.sav")).unwrap();
    assert_eq!(h1, h2);
    assert_eq!(n1, 11);
    assert_eq!(h1, "b94d27b9934d3e08a52e52d7da7dabfac484efe37a5380ee9088f7ace2efcde9");
    let files: Vec<_> = walk(&dir.path().join("objects"));
    assert_eq!(files.len(), 1, "one object, no temp files left: {files:?}");
    assert_eq!(read_all(&store, &h1), b"hello world");
}

#[test]
fn empty_files_are_stored() {
    let dir = tempfile::tempdir().unwrap();
    let store = ObjectStore::new(dir.path().join("objects"));
    fs::write(dir.path().join("e"), b"").unwrap();
    let (h, n) = store.put_file(&dir.path().join("e")).unwrap();
    assert_eq!(n, 0);
    assert!(read_all(&store, &h).is_empty());
}

#[test]
fn missing_object_is_a_clear_error() {
    let dir = tempfile::tempdir().unwrap();
    let store = ObjectStore::new(dir.path().join("objects"));
    let err = store.open("00ff").err().unwrap().to_string();
    assert!(err.contains("missing"), "{err}");
}

#[test]
fn gc_removes_only_old_unreferenced_objects() {
    let dir = tempfile::tempdir().unwrap();
    let store = ObjectStore::new(dir.path().join("objects"));
    let put = |name: &str, body: &str| {
        let p = dir.path().join(name);
        fs::write(&p, body).unwrap();
        store.put_file(&p).unwrap().0
    };
    let kept = put("k", "kept");
    let old = put("o", "old and unused");
    let fresh = put("f", "fresh and unused");
    let hour_ago = filetime::FileTime::from_unix_time(chrono::Utc::now().timestamp() - 7200, 0);
    for h in [&kept, &old] {
        filetime::set_file_mtime(store.path(h), hour_ago).unwrap();
    }
    let refs: HashSet<String> = [kept.clone()].into();
    let freed = store.gc(&refs, Duration::from_secs(3600)).unwrap();
    assert!(freed > 0);
    assert!(store.path(&kept).is_file());
    assert!(!store.path(&old).exists());
    assert!(store.path(&fresh).is_file(), "recent objects survive: a backup may be using them");
    assert_eq!(store.sizes(&refs), fs::metadata(store.path(&kept)).unwrap().len());
    assert_eq!(store.size(), store.sizes(&[kept, fresh].into()));
}

#[test]
fn reusing_an_object_refreshes_its_time() {
    let dir = tempfile::tempdir().unwrap();
    let store = ObjectStore::new(dir.path().join("objects"));
    let p = dir.path().join("x");
    fs::write(&p, "same").unwrap();
    let (h, _) = store.put_file(&p).unwrap();
    let old = filetime::FileTime::from_unix_time(chrono::Utc::now().timestamp() - 7200, 0);
    filetime::set_file_mtime(store.path(&h), old).unwrap();
    store.put_file(&p).unwrap();
    store.gc(&HashSet::new(), Duration::from_secs(3600)).unwrap();
    assert!(store.path(&h).is_file());
}

fn walk(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    for e in fs::read_dir(dir).unwrap().flatten() {
        if e.path().is_dir() {
            out.extend(walk(&e.path()));
        } else {
            out.push(e.path());
        }
    }
    out
}

/// The stored copy went bad on the drive. A new backup of the same file must not trust it.
#[test]
fn a_damaged_object_is_stored_again() {
    let dir = tempfile::tempdir().unwrap();
    let store = ObjectStore::new(dir.path().join("objects"));
    let p = dir.path().join("a.sav");
    fs::write(&p, b"the only good copy").unwrap();
    let (h, _) = store.put_file(&p).unwrap();
    let mut bytes = fs::read(store.path(&h)).unwrap();
    let mid = bytes.len() / 2;
    bytes[mid] ^= 0xff;
    fs::write(store.path(&h), &bytes).unwrap();
    assert!(!store.is_intact(&h));
    let (again, _) = store.put_file(&p).unwrap();
    assert_eq!(again, h);
    assert_eq!(read_all(&store, &h), b"the only good copy");
}
