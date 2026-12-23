//! The portable `.checkpoint` archive format: a zip holding `manifest.json` and
//! `files/<rootIndex>/<relative path>`. Roots are stored as templates so a restore
//! can re-resolve them on any PC.
//!
//! Versions inside the vault are *stored* archives (format 2): the zip holds only
//! the manifest, and file contents come from the vault's object store (see
//! [`crate::objects`]). Exports and backup files are always standalone (format 1).

use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Component, Path};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::detect::SaveSet;
use crate::objects::ObjectStore;
use crate::{Error, Result};

/// Standalone archives: every file is inside the zip.
pub const FORMAT: u32 = 1;
/// Stored archives: only the manifest is inside; contents are in the object store.
pub const STORED_FORMAT: u32 = 2;
pub const STORE_OBJECTS: &str = "objects";
pub const EXTENSION: &str = "checkpoint";
const MANIFEST: &str = "manifest.json";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArchiveGame {
    pub key: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steam: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gog: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArchiveSource {
    pub machine: String,
    pub store: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArchiveRoot {
    pub template: String,
    pub original: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArchiveFile {
    pub root: usize,
    pub path: String,
    pub size: u64,
    pub modified: DateTime<Utc>,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArchiveManifest {
    pub format: u32,
    pub app: String,
    pub created: DateTime<Utc>,
    pub game: ArchiveGame,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub source: ArchiveSource,
    pub roots: Vec<ArchiveRoot>,
    pub files: Vec<ArchiveFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub registry: Option<serde_json::Value>,
    /// Why the backup was made: manual, scheduled, safety, imported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// Save-state fingerprint at backup time (see `vault::fingerprint`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fingerprint: Option<String>,
    /// Which of the game's saves this backup belongs to (id and name).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot_name: Option<String>,
    /// Made while the game was running.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub while_playing: bool,
    /// Where file contents live when they aren't in the zip ("objects").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub store: Option<String>,
}

impl ArchiveManifest {
    pub fn total_size(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }
}

/// What the caller supplies besides the files.
#[derive(Debug, Clone)]
pub struct ArchiveMeta {
    pub game: ArchiveGame,
    pub label: Option<String>,
    pub source: ArchiveSource,
    pub registry: Option<serde_json::Value>,
    pub kind: Option<String>,
    pub fingerprint: Option<String>,
    pub slot: Option<String>,
    pub slot_name: Option<String>,
    pub while_playing: bool,
}

fn entry_name(f: &ArchiveFile) -> String {
    format!("files/{}/{}", f.root, f.path)
}

/// Relative, forward-slash, no `..`, no drive letters or UNC prefixes.
pub fn is_safe_relative(p: &str) -> bool {
    if p.is_empty() || p.contains('\\') || p.contains(':') || p.starts_with('/') {
        return false;
    }
    Path::new(p).components().all(|c| matches!(c, Component::Normal(_)))
}

struct HashingWriter<W: Write> {
    inner: W,
    hasher: Sha256,
}

impl<W: Write> Write for HashingWriter<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let n = self.inner.write(buf)?;
        self.hasher.update(&buf[..n]);
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

/// Write an archive of `saves` to `dest` (via `dest.partial`, then rename).
/// `progress(done_bytes, total_bytes)` is called after each file.
pub fn write_archive(dest: &Path, meta: ArchiveMeta, saves: &SaveSet, progress: &mut dyn FnMut(u64, u64)) -> Result<ArchiveManifest> {
    if saves.files.is_empty() && meta.registry.is_none() {
        return Err(Error::msg("No save files were found to back up."));
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let partial = dest.with_file_name(format!("{}.partial", dest.file_name().unwrap_or_default().to_string_lossy()));
    let result = (|| -> Result<ArchiveManifest> {
        let mut zip = zip::ZipWriter::new(File::create(&partial)?);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .large_file(true);
        let total = saves.total_size();
        let mut done = 0u64;
        let mut files = Vec::with_capacity(saves.files.len());
        for f in &saves.files {
            let mut src = File::open(&f.abs).map_err(|e| Error::msg(format!("Couldn't read {}. {}", f.abs.display(), crate::explain::io(&e))))?;
            let mut entry = ArchiveFile { root: f.root, path: f.rel.clone(), size: 0, modified: f.modified, sha256: String::new() };
            zip.start_file(entry_name(&entry), opts)?;
            let mut hw = HashingWriter { inner: &mut zip, hasher: Sha256::new() };
            entry.size = io::copy(&mut src, &mut hw)?;
            entry.sha256 = hex::encode(hw.hasher.finalize());
            done += entry.size;
            progress(done, total);
            files.push(entry);
        }
        let manifest = ArchiveManifest {
            format: FORMAT,
            app: format!("Checkpoint {}", env!("CARGO_PKG_VERSION")),
            created: Utc::now(),
            game: meta.game,
            label: meta.label,
            source: meta.source,
            roots: saves
                .roots
                .iter()
                .map(|r| ArchiveRoot { template: r.template.clone(), original: r.path.to_string_lossy().into_owned() })
                .collect(),
            files,
            registry: meta.registry,
            kind: meta.kind,
            fingerprint: meta.fingerprint,
            slot: meta.slot,
            slot_name: meta.slot_name,
            while_playing: meta.while_playing,
            store: None,
        };
        zip.start_file(MANIFEST, opts)?;
        zip.write_all(serde_json::to_string_pretty(&manifest)?.as_bytes())?;
        zip.finish()?.sync_all()?;
        Ok(manifest)
    })();
    match result {
        Ok(m) => {
            crate::files::replace(&partial, dest)?;
            Ok(m)
        }
        Err(e) => {
            let _ = std::fs::remove_file(&partial);
            Err(e)
        }
    }
}

fn partial_of(dest: &Path) -> std::path::PathBuf {
    dest.with_file_name(format!("{}.partial", dest.file_name().unwrap_or_default().to_string_lossy()))
}

/// Write a zip holding only `manifest` to `dest` (via `dest.partial`, then rename).
fn write_manifest_only(dest: &Path, manifest: &ArchiveManifest) -> Result<()> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let partial = partial_of(dest);
    let res = (|| -> Result<()> {
        let mut zip = zip::ZipWriter::new(File::create(&partial)?);
        zip.start_file(MANIFEST, zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated))?;
        zip.write_all(serde_json::to_string_pretty(manifest)?.as_bytes())?;
        zip.finish()?.sync_all()?;
        Ok(())
    })();
    match res {
        Ok(()) => Ok(crate::files::replace(&partial, dest)?),
        Err(e) => {
            let _ = std::fs::remove_file(&partial);
            Err(e)
        }
    }
}

/// Write a version of `saves` whose file contents go into `objects` and whose zip at
/// `dest` holds only the manifest. Unchanged files cost no extra space.
pub fn write_stored_archive(
    dest: &Path,
    meta: ArchiveMeta,
    saves: &SaveSet,
    objects: &ObjectStore,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<ArchiveManifest> {
    if saves.files.is_empty() && meta.registry.is_none() {
        return Err(Error::msg("No save files were found to back up."));
    }
    let total = saves.total_size();
    let mut done = 0u64;
    let mut files = Vec::with_capacity(saves.files.len());
    for f in &saves.files {
        let (sha256, size) = objects.put_file(&f.abs)?;
        done += size;
        progress(done, total);
        files.push(ArchiveFile { root: f.root, path: f.rel.clone(), size, modified: f.modified, sha256 });
    }
    let manifest = ArchiveManifest {
        format: STORED_FORMAT,
        app: format!("Checkpoint {}", env!("CARGO_PKG_VERSION")),
        created: Utc::now(),
        game: meta.game,
        label: meta.label,
        source: meta.source,
        roots: saves.roots.iter().map(|r| ArchiveRoot { template: r.template.clone(), original: r.path.to_string_lossy().into_owned() }).collect(),
        files,
        registry: meta.registry,
        kind: meta.kind,
        fingerprint: meta.fingerprint,
        slot: meta.slot,
        slot_name: meta.slot_name,
        while_playing: meta.while_playing,
        store: Some(STORE_OBJECTS.into()),
    };
    write_manifest_only(dest, &manifest)?;
    Ok(manifest)
}

/// Make a standalone copy of the archive at `src` at `dest`: a stored version gets its
/// files put back inside, so the copy opens on any PC. Every file is checked on the way.
pub fn write_standalone(src: &Path, dest: &Path) -> Result<ArchiveManifest> {
    let mut reader = ArchiveReader::open(src)?;
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let partial = partial_of(dest);
    let res = (|| -> Result<ArchiveManifest> {
        if !reader.is_stored() {
            std::fs::copy(src, &partial)?;
            return Ok(reader.manifest.clone());
        }
        let mut manifest = reader.manifest.clone();
        manifest.format = FORMAT;
        manifest.store = None;
        let mut zip = zip::ZipWriter::new(File::create(&partial)?);
        let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated).large_file(true);
        for f in &manifest.files {
            zip.start_file(entry_name(f), opts)?;
            reader.copy_verified(f, &mut zip)?;
        }
        zip.start_file(MANIFEST, opts)?;
        zip.write_all(serde_json::to_string_pretty(&manifest)?.as_bytes())?;
        zip.finish()?.sync_all()?;
        Ok(manifest)
    })();
    match res {
        Ok(m) => {
            crate::files::replace(&partial, dest)?;
            Ok(m)
        }
        Err(e) => {
            let _ = std::fs::remove_file(&partial);
            Err(e)
        }
    }
}

/// Turn a standalone archive in the vault into a stored one, moving its files into
/// `objects`. Returns `false` when it was already stored. Every file is checked
/// against its recorded hash first; on any mismatch the archive is left as it was.
pub fn convert_to_stored(path: &Path, objects: &ObjectStore) -> Result<bool> {
    take_in(path, objects, |_| {})
}

/// [`convert_to_stored`], with `change` made to the manifest on the way.
pub fn take_in(path: &Path, objects: &ObjectStore, change: impl FnOnce(&mut ArchiveManifest)) -> Result<bool> {
    let mut reader = ArchiveReader::open(path)?;
    if reader.is_stored() {
        return Ok(false);
    }
    for f in &reader.manifest.files {
        let mut entry = reader.zip.by_name(&entry_name(f)).map_err(|_| Error::msg(format!("{} is missing from {}", f.path, path.display())))?;
        let (hash, _) = objects.put_reader(&mut entry)?;
        if hash != f.sha256.to_lowercase() {
            return Err(Error::msg(format!("{} in {} doesn't match its checksum; left as it was.", f.path, path.display())));
        }
    }
    let mut manifest = reader.manifest.clone();
    manifest.format = STORED_FORMAT;
    manifest.store = Some(STORE_OBJECTS.into());
    change(&mut manifest);
    drop(reader); // Windows can't replace a file that is open.
    write_manifest_only(path, &manifest)?;
    Ok(true)
}

/// An opened, validated archive.
pub struct ArchiveReader {
    zip: zip::ZipArchive<File>,
    /// Set for stored versions: where their file contents are.
    objects: Option<ObjectStore>,
    pub manifest: ArchiveManifest,
}

impl ArchiveReader {
    pub fn open(path: &Path) -> Result<ArchiveReader> {
        let bad = |why: &str| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            Error::msg(format!(
                "{name} isn't a Checkpoint backup, or it's damaged. Pick a .checkpoint file, or check it finished \
                 copying. Details: {} ({why})",
                path.display()
            ))
        };
        let mut zip = zip::ZipArchive::new(File::open(path)?).map_err(|_| bad("not a zip file"))?;
        let manifest: ArchiveManifest = {
            let mut entry = zip.by_name(MANIFEST).map_err(|_| bad("manifest.json missing"))?;
            let mut s = String::new();
            entry.read_to_string(&mut s)?;
            serde_json::from_str(&s).map_err(|e| bad(&format!("manifest unreadable: {e}")))?
        };
        let newer = || Error::msg("This archive was made by a newer version of Checkpoint. Update the app to restore it.");
        if manifest.format > STORED_FORMAT || (manifest.format > FORMAT && manifest.store.is_none()) {
            return Err(newer());
        }
        let objects = match manifest.store.as_deref() {
            None => None,
            Some(STORE_OBJECTS) => {
                // <vault>/<game>/<version>.checkpoint  ->  <vault>/objects
                let dir = path.parent().and_then(|p| p.parent()).map(|v| v.join(crate::objects::DIR));
                match dir.filter(|d| d.is_dir()) {
                    Some(d) => Some(ObjectStore::new(d)),
                    None => {
                        let name = path.file_name().unwrap_or_default().to_string_lossy();
                        return Err(Error::msg(format!(
                            "{name} is part of a Checkpoint backups folder and can't be opened on its own. In Checkpoint, open the \
                             game's earlier backups and use Save as a file to make a copy that can."
                        )));
                    }
                }
            }
            Some(_) => return Err(newer()),
        };
        for f in &manifest.files {
            if f.root >= manifest.roots.len() || !is_safe_relative(&f.path) {
                return Err(bad(&format!("unsafe file path \"{}\"", f.path)));
            }
        }
        Ok(ArchiveReader { zip, objects, manifest })
    }

    /// True for versions whose file contents live in the vault's object store.
    pub fn is_stored(&self) -> bool {
        self.objects.is_some()
    }

    /// Read a file fully, verifying its hash.
    pub fn read_file(&mut self, f: &ArchiveFile) -> Result<Vec<u8>> {
        let mut buf = Vec::with_capacity(f.size as usize);
        self.copy_verified(f, &mut buf)?;
        Ok(buf)
    }

    fn copy_verified(&mut self, f: &ArchiveFile, out: &mut dyn Write) -> Result<()> {
        let mut entry: Box<dyn Read + '_> = match &self.objects {
            Some(objects) => objects.open(&f.sha256)?,
            None => Box::new(
                self.zip
                    .by_name(&entry_name(f))
                    .map_err(|_| Error::msg(format!("This backup is incomplete: {} is missing from it. Pick another backup.", f.path)))?,
            ),
        };
        let mut hw = HashingWriter { inner: out, hasher: Sha256::new() };
        io::copy(&mut entry, &mut hw)?;
        if hex::encode(hw.hasher.finalize()) != f.sha256.to_lowercase() {
            return Err(Error::msg(format!(
                "This backup is damaged: {} doesn't match what was saved. Pick another backup. Details: checksum mismatch",
                f.path
            )));
        }
        Ok(())
    }

    /// Extract one file to `dest` atomically: temp file in the same folder, verify, rename.
    /// The file gets the current time, not the date it had when it was backed up.
    pub fn extract_to(&mut self, f: &ArchiveFile, dest: &Path) -> Result<()> {
        let parent = dest.parent().ok_or_else(|| Error::msg("invalid destination"))?;
        std::fs::create_dir_all(parent)?;
        let tmp = parent.join(format!(".{}.checkpoint-tmp", dest.file_name().unwrap_or_default().to_string_lossy()));
        let res = (|| -> Result<()> {
            let mut out = File::create(&tmp)?;
            self.copy_verified(f, &mut out)?;
            out.sync_all()?;
            drop(out);
            // The file keeps today's date: launchers' cloud sync compares dates, and an
            // old date can make it put its own copy back over the restored one.
            crate::files::replace(&tmp, dest)?;
            Ok(())
        })();
        if res.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        res
    }

    /// Read a file back and check it against its checksum.
    pub fn check(&mut self, f: &ArchiveFile) -> Result<()> {
        self.copy_verified(f, &mut io::sink())
    }

    /// Check every file's checksum.
    pub fn verify(&mut self) -> Result<()> {
        let files = self.manifest.files.clone();
        files.iter().try_for_each(|f| self.check(f))
    }
}

#[cfg(test)]
#[path = "archive_tests.rs"]
mod tests;
