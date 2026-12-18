//! The portable `.checkpoint` archive format: a zip holding `manifest.json` and
//! `files/<rootIndex>/<relative path>`. Roots are stored as templates so a restore
//! can re-resolve them on any PC.

use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Component, Path};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::detect::SaveSet;
use crate::{Error, Result};

pub const FORMAT: u32 = 1;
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
        };
        zip.start_file(MANIFEST, opts)?;
        zip.write_all(serde_json::to_string_pretty(&manifest)?.as_bytes())?;
        zip.finish()?.sync_all()?;
        Ok(manifest)
    })();
    match result {
        Ok(m) => {
            std::fs::rename(&partial, dest)?;
            Ok(m)
        }
        Err(e) => {
            let _ = std::fs::remove_file(&partial);
            Err(e)
        }
    }
}

/// An opened, validated archive.
pub struct ArchiveReader {
    zip: zip::ZipArchive<File>,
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
        if manifest.format > FORMAT {
            return Err(Error::msg("This archive was made by a newer version of Checkpoint. Update the app to restore it."));
        }
        for f in &manifest.files {
            if f.root >= manifest.roots.len() || !is_safe_relative(&f.path) {
                return Err(bad(&format!("unsafe file path \"{}\"", f.path)));
            }
        }
        Ok(ArchiveReader { zip, manifest })
    }

    /// Read a file fully, verifying its hash.
    pub fn read_file(&mut self, f: &ArchiveFile) -> Result<Vec<u8>> {
        let mut buf = Vec::with_capacity(f.size as usize);
        self.copy_verified(f, &mut buf)?;
        Ok(buf)
    }

    fn copy_verified(&mut self, f: &ArchiveFile, out: &mut dyn Write) -> Result<()> {
        let mut entry = self.zip.by_name(&entry_name(f)).map_err(|_| Error::msg(format!("This backup is incomplete: {} is missing from it. Pick another version.", f.path)))?;
        let mut hw = HashingWriter { inner: out, hasher: Sha256::new() };
        io::copy(&mut entry, &mut hw)?;
        if hex::encode(hw.hasher.finalize()) != f.sha256.to_lowercase() {
            return Err(Error::msg(format!(
                "This backup is damaged: {} doesn't match what was saved. Pick another version. Details: checksum mismatch",
                f.path
            )));
        }
        Ok(())
    }

    /// Extract one file to `dest` atomically: temp file in the same folder, verify, rename.
    pub fn extract_to(&mut self, f: &ArchiveFile, dest: &Path) -> Result<()> {
        let parent = dest.parent().ok_or_else(|| Error::msg("invalid destination"))?;
        std::fs::create_dir_all(parent)?;
        let tmp = parent.join(format!(".{}.checkpoint-tmp", dest.file_name().unwrap_or_default().to_string_lossy()));
        let res = (|| -> Result<()> {
            let mut out = File::create(&tmp)?;
            self.copy_verified(f, &mut out)?;
            out.sync_all()?;
            drop(out);
            let mtime = filetime_from(f.modified);
            let _ = std::fs::File::options().write(true).open(&tmp).and_then(|h| h.set_modified(mtime));
            std::fs::rename(&tmp, dest)?;
            Ok(())
        })();
        if res.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        res
    }

    /// Check every file's checksum.
    pub fn verify(&mut self) -> Result<()> {
        let files = self.manifest.files.clone();
        for f in &files {
            self.copy_verified(f, &mut io::sink())?;
        }
        Ok(())
    }
}

fn filetime_from(t: DateTime<Utc>) -> std::time::SystemTime {
    std::time::SystemTime::from(t)
}

#[cfg(test)]
#[path = "archive_tests.rs"]
mod tests;
