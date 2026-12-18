//! A backup file made on the Backup page: one `.checkpoint` zip that holds several
//! games' archives (stored as they are, under `games/`) plus, optionally, a copy of
//! Checkpoint's settings. `bundle.json` marks it and lists what is inside.

use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::archive::ArchiveReader;
use crate::{Error, Result};

pub const FORMAT: u32 = 1;
const INDEX: &str = "bundle.json";
const SETTINGS: &str = "settings.json";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BundleGame {
    pub key: String,
    pub title: String,
    /// Entry name inside the bundle, e.g. `games/hades.checkpoint`.
    pub file: String,
    pub created: DateTime<Utc>,
    pub size: u64,
    pub file_count: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BundleInfo {
    pub format: u32,
    pub app: String,
    pub created: DateTime<Utc>,
    pub machine: String,
    pub games: Vec<BundleGame>,
    pub has_settings: bool,
}

/// Write `archives` (single-game `.checkpoint` files) and optional settings JSON into
/// one bundle at `dest`. The file appears only once it is complete.
pub fn write_bundle(dest: &Path, machine: &str, archives: &[PathBuf], settings: Option<&[u8]>) -> Result<BundleInfo> {
    if archives.is_empty() && settings.is_none() {
        return Err(Error::msg("Choose at least one game, or include Checkpoint's settings."));
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| Error::msg(format!("Couldn't use {}. {}", parent.display(), crate::explain::io(&e))))?;
    }
    let partial = dest.with_file_name(format!("{}.partial", dest.file_name().unwrap_or_default().to_string_lossy()));
    let result = (|| -> Result<BundleInfo> {
        let mut zip = zip::ZipWriter::new(File::create(&partial)?);
        // Game archives are already compressed: store them as they are.
        let stored = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored).large_file(true);
        let deflated = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let mut games = Vec::with_capacity(archives.len());
        let mut used = std::collections::HashSet::new();
        for path in archives {
            let m = ArchiveReader::open(path)?.manifest;
            let base = crate::vault::slug(&m.game.title);
            let mut name = format!("games/{base}.checkpoint");
            let mut n = 2;
            while !used.insert(name.clone()) {
                name = format!("games/{base}-{n}.checkpoint");
                n += 1;
            }
            zip.start_file(&name, stored)?;
            io::copy(&mut File::open(path)?, &mut zip)?;
            games.push(BundleGame {
                key: m.game.key.clone(),
                title: m.game.title.clone(),
                file: name,
                created: m.created,
                size: m.total_size(),
                file_count: m.files.len(),
            });
        }
        if let Some(s) = settings {
            zip.start_file(SETTINGS, deflated)?;
            zip.write_all(s)?;
        }
        let info = BundleInfo {
            format: FORMAT,
            app: format!("Checkpoint {}", env!("CARGO_PKG_VERSION")),
            created: Utc::now(),
            machine: machine.to_string(),
            games,
            has_settings: settings.is_some(),
        };
        zip.start_file(INDEX, deflated)?;
        zip.write_all(serde_json::to_string_pretty(&info)?.as_bytes())?;
        zip.finish()?.sync_all()?;
        Ok(info)
    })();
    match result {
        Ok(info) => {
            std::fs::rename(&partial, dest)?;
            Ok(info)
        }
        Err(e) => {
            let _ = std::fs::remove_file(&partial);
            Err(e)
        }
    }
}

fn open_zip(path: &Path) -> Result<zip::ZipArchive<File>> {
    let f = File::open(path).map_err(|e| Error::msg(format!("Couldn't open {}. {}", path.display(), crate::explain::io(&e))))?;
    zip::ZipArchive::new(f).map_err(|_| Error::msg(format!("{} isn't a Checkpoint file, or it is damaged.", path.display())))
}

/// Whether `path` is a multi-game backup file (as opposed to a single game's archive).
pub fn is_bundle(path: &Path) -> bool {
    open_zip(path).is_ok_and(|mut z| z.by_name(INDEX).is_ok())
}

pub fn read_bundle(path: &Path) -> Result<BundleInfo> {
    let mut z = open_zip(path)?;
    let mut s = String::new();
    z.by_name(INDEX)
        .map_err(|_| Error::msg("This file holds a single game's backup, not a backup of several games."))?
        .read_to_string(&mut s)?;
    let info: BundleInfo = serde_json::from_str(&s).map_err(|_| Error::msg("This backup file is damaged: its list of games can't be read."))?;
    if info.format > FORMAT {
        return Err(Error::msg("This backup was made by a newer version of Checkpoint. Update Checkpoint to open it."));
    }
    Ok(info)
}

/// The settings copy stored in the bundle, if any.
pub fn read_settings(path: &Path) -> Result<Option<Vec<u8>>> {
    let mut z = open_zip(path)?;
    let Ok(mut f) = z.by_name(SETTINGS) else { return Ok(None) };
    let mut buf = Vec::new();
    f.read_to_end(&mut buf)?;
    Ok(Some(buf))
}

/// Copy one game's archive out of the bundle to `dest`. `file` must be listed in the
/// bundle's own index.
pub fn extract_game(path: &Path, file: &str, dest: &Path) -> Result<()> {
    let info = read_bundle(path)?;
    if !info.games.iter().any(|g| g.file == file) || !file.starts_with("games/") || file.contains("..") {
        return Err(Error::msg("That game isn't in this backup file."));
    }
    let mut z = open_zip(path)?;
    let mut entry = z.by_name(file).map_err(|_| Error::msg("This backup file is damaged: a game's data is missing."))?;
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut out = File::create(dest)?;
    io::copy(&mut entry, &mut out)?;
    out.sync_all()?;
    Ok(())
}

#[cfg(test)]
#[path = "bundle_tests.rs"]
mod tests;
