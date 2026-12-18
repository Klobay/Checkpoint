//! The vault: where backups live. Each backup is a `.checkpoint` archive in
//! `<vault>/<game-slug>/`. `index.json` caches metadata and user edits (labels,
//! pins); it is rebuilt from the archives when missing or out of date.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::archive::{self, ArchiveGame, ArchiveMeta, ArchiveReader, ArchiveSource};
use crate::detect::SaveSet;
use crate::{Error, Result};

const INDEX: &str = "index.json";
pub const SAFETY_PIN_DAYS: i64 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BackupKind {
    Manual,
    Scheduled,
    Safety,
    Imported,
}

impl BackupKind {
    fn as_str(&self) -> &'static str {
        match self {
            BackupKind::Manual => "manual",
            BackupKind::Scheduled => "scheduled",
            BackupKind::Safety => "safety",
            BackupKind::Imported => "imported",
        }
    }
    fn parse(s: Option<&str>) -> BackupKind {
        match s {
            Some("scheduled") => BackupKind::Scheduled,
            Some("safety") => BackupKind::Safety,
            Some("imported") => BackupKind::Imported,
            _ => BackupKind::Manual,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupEntry {
    pub id: String,
    pub game_key: String,
    pub title: String,
    pub path: PathBuf,
    pub created: DateTime<Utc>,
    pub size: u64,
    pub file_count: usize,
    pub label: Option<String>,
    pub pinned: bool,
    pub pinned_until: Option<DateTime<Utc>>,
    pub kind: BackupKind,
    pub fingerprint: String,
    pub machine: String,
}

impl BackupEntry {
    /// Retention never deletes protected backups.
    pub fn is_protected(&self, now: DateTime<Utc>) -> bool {
        self.pinned || self.pinned_until.is_some_and(|u| u > now)
    }
}

pub struct BackupRequest<'a> {
    pub game: ArchiveGame,
    pub saves: &'a SaveSet,
    pub label: Option<String>,
    pub kind: BackupKind,
    pub machine: String,
    pub store: String,
    pub registry: Option<serde_json::Value>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Index {
    version: u32,
    entries: Vec<BackupEntry>,
}

/// Fingerprint of a save set's state: root templates, relative paths, sizes and
/// modification times (seconds). Cheap — no file contents are read.
pub fn fingerprint(saves: &SaveSet) -> String {
    let mut rows: Vec<String> = saves
        .files
        .iter()
        .map(|f| format!("{}|{}|{}|{}", saves.roots[f.root].template, f.rel, f.size, f.modified.timestamp()))
        .collect();
    rows.sort();
    rows.extend(saves.registry_keys.iter().map(|k| format!("reg|{k}")));
    hex::encode(Sha256::digest(rows.join("\n").as_bytes()))[..16].to_string()
}

/// Folder-safe slug: lowercase ASCII letters/digits separated by `-`.
pub fn slug(title: &str) -> String {
    let mut out = String::new();
    for c in title.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let s = out.trim_end_matches('-').to_string();
    if s.is_empty() {
        "game".into()
    } else {
        s.chars().take(60).collect()
    }
}

pub struct Vault {
    pub root: PathBuf,
    lock: Mutex<()>,
}

impl Vault {
    /// Open (and create if needed) a vault. Fails clearly when the folder's drive
    /// or parent folder is not available.
    pub fn open(root: &Path) -> Result<Vault> {
        if !root.is_dir() {
            let parent_ok = root.parent().is_some_and(|p| p.is_dir());
            if !parent_ok {
                return Err(Error::msg(format!(
                    "The vault folder {} isn't available. Is the drive connected? You can pick another folder in Settings.",
                    root.display()
                )));
            }
            std::fs::create_dir_all(root)?;
        }
        Ok(Vault { root: root.to_path_buf(), lock: Mutex::new(()) })
    }

    fn load_index(&self) -> Index {
        let Ok(s) = std::fs::read_to_string(self.root.join(INDEX)) else { return Index::default() };
        let mut idx: Index = serde_json::from_str(&s).unwrap_or_default();
        for e in &mut idx.entries {
            e.path = self.root.join(&e.path);
        }
        idx
    }

    fn save_index(&self, idx: &Index) -> Result<()> {
        let rel = Index {
            version: 1,
            entries: idx
                .entries
                .iter()
                .map(|e| {
                    let mut e = e.clone();
                    if let Ok(r) = e.path.strip_prefix(&self.root) {
                        e.path = r.to_path_buf();
                    }
                    e
                })
                .collect(),
        };
        let tmp = self.root.join("index.json.partial");
        std::fs::write(&tmp, serde_json::to_vec_pretty(&rel)?)?;
        std::fs::rename(tmp, self.root.join(INDEX))?;
        Ok(())
    }

    fn entry_from_archive(path: &Path) -> Result<BackupEntry> {
        let r = ArchiveReader::open(path)?;
        let m = r.manifest;
        let kind = BackupKind::parse(m.kind.as_deref());
        Ok(BackupEntry {
            id: uuid::Uuid::new_v4().simple().to_string(),
            game_key: m.game.key.clone(),
            title: m.game.title.clone(),
            path: path.to_path_buf(),
            created: m.created,
            size: m.total_size(),
            file_count: m.files.len(),
            label: m.label.clone(),
            pinned: false,
            pinned_until: (kind == BackupKind::Safety).then(|| m.created + Duration::days(SAFETY_PIN_DAYS)),
            kind,
            fingerprint: m.fingerprint.clone().unwrap_or_default(),
            machine: m.source.machine.clone(),
        })
    }

    /// Bring the index in line with the archives on disk.
    fn sync(&self) -> Result<Index> {
        let mut idx = self.load_index();
        let before = idx.entries.len();
        idx.entries.retain(|e| e.path.is_file());
        let mut changed = before != idx.entries.len();
        for game_dir in std::fs::read_dir(&self.root)?.filter_map(|e| e.ok()) {
            if !game_dir.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                continue;
            }
            for f in std::fs::read_dir(game_dir.path())?.filter_map(|e| e.ok()) {
                let p = f.path();
                if p.extension().and_then(|e| e.to_str()) != Some(archive::EXTENSION) {
                    continue;
                }
                if idx.entries.iter().any(|e| e.path == p) {
                    continue;
                }
                if let Ok(e) = Self::entry_from_archive(&p) {
                    idx.entries.push(e);
                    changed = true;
                }
            }
        }
        idx.entries.sort_by(|a, b| b.created.cmp(&a.created));
        if changed || !self.root.join(INDEX).exists() {
            self.save_index(&idx)?;
        }
        Ok(idx)
    }

    /// All backups, newest first.
    pub fn list(&self) -> Result<Vec<BackupEntry>> {
        let _g = self.lock.lock().unwrap();
        Ok(self.sync()?.entries)
    }

    pub fn get(&self, id: &str) -> Result<BackupEntry> {
        self.list()?.into_iter().find(|e| e.id == id).ok_or_else(|| Error::msg("That backup no longer exists."))
    }

    fn edit(&self, id: &str, f: impl FnOnce(&mut BackupEntry)) -> Result<BackupEntry> {
        let _g = self.lock.lock().unwrap();
        let mut idx = self.sync()?;
        let e = idx.entries.iter_mut().find(|e| e.id == id).ok_or_else(|| Error::msg("That backup no longer exists."))?;
        f(e);
        let out = e.clone();
        self.save_index(&idx)?;
        Ok(out)
    }

    pub fn set_label(&self, id: &str, label: Option<String>) -> Result<BackupEntry> {
        let label = label.map(|l| l.trim().to_string()).filter(|l| !l.is_empty());
        self.edit(id, |e| e.label = label)
    }

    pub fn set_pinned(&self, id: &str, pinned: bool) -> Result<BackupEntry> {
        self.edit(id, |e| {
            e.pinned = pinned;
            if !pinned {
                e.pinned_until = None;
            }
        })
    }

    pub fn delete(&self, id: &str) -> Result<()> {
        let _g = self.lock.lock().unwrap();
        let mut idx = self.sync()?;
        let Some(pos) = idx.entries.iter().position(|e| e.id == id) else { return Ok(()) };
        let e = idx.entries.remove(pos);
        if e.path.exists() {
            std::fs::remove_file(&e.path)?;
        }
        if let Some(dir) = e.path.parent() {
            let _ = std::fs::remove_dir(dir); // only succeeds when empty
        }
        self.save_index(&idx)
    }

    pub fn backup(&self, req: BackupRequest<'_>, progress: &mut dyn FnMut(u64, u64)) -> Result<BackupEntry> {
        if req.saves.files.is_empty() && req.registry.is_none() {
            return Err(Error::msg(format!("No save files were found for {}.", req.game.title)));
        }
        let created = Utc::now();
        let id = uuid::Uuid::new_v4().simple().to_string();
        let dir = self.root.join(slug(&req.game.title));
        let path = dir.join(format!("{}-{}.{}", created.format("%Y%m%d-%H%M%S"), &id[..8], archive::EXTENSION));
        let fp = fingerprint(req.saves);
        let m = archive::write_archive(
            &path,
            ArchiveMeta {
                game: req.game.clone(),
                label: req.label.clone(),
                source: ArchiveSource { machine: req.machine.clone(), store: req.store.clone() },
                registry: req.registry.clone(),
                kind: Some(req.kind.as_str().to_string()),
                fingerprint: Some(fp.clone()),
            },
            req.saves,
            progress,
        )?;
        let entry = BackupEntry {
            id,
            game_key: req.game.key,
            title: req.game.title,
            path,
            created: m.created,
            size: m.total_size(),
            file_count: m.files.len(),
            label: req.label,
            pinned: false,
            pinned_until: (req.kind == BackupKind::Safety).then(|| m.created + Duration::days(SAFETY_PIN_DAYS)),
            kind: req.kind,
            fingerprint: fp,
            machine: req.machine,
        };
        let _g = self.lock.lock().unwrap();
        let mut idx = self.load_index();
        idx.entries.retain(|e| e.path != entry.path);
        idx.entries.insert(0, entry.clone());
        self.save_index(&idx)?;
        Ok(entry)
    }

    /// Copy an external archive into the vault. Returns the existing entry when an
    /// identical archive (same game, creation time and fingerprint) is already there.
    pub fn import(&self, path: &Path) -> Result<BackupEntry> {
        let m = ArchiveReader::open(path)?.manifest;
        if path.starts_with(&self.root) {
            if let Some(e) = self.list()?.into_iter().find(|e| e.path == path) {
                return Ok(e);
            }
        }
        if let Some(e) = self
            .list()?
            .into_iter()
            .find(|e| e.game_key == m.game.key && e.created == m.created && e.fingerprint == m.fingerprint.clone().unwrap_or_default())
        {
            return Ok(e);
        }
        let dir = self.root.join(slug(&m.game.title));
        std::fs::create_dir_all(&dir)?;
        let id = uuid::Uuid::new_v4().simple().to_string();
        let dest = dir.join(format!("{}-{}.{}", m.created.format("%Y%m%d-%H%M%S"), &id[..8], archive::EXTENSION));
        let tmp = dest.with_extension("partial");
        std::fs::copy(path, &tmp)?;
        std::fs::rename(&tmp, &dest)?;
        let mut entry = Self::entry_from_archive(&dest)?;
        entry.id = id;
        if entry.kind != BackupKind::Safety {
            entry.kind = BackupKind::Imported;
        }
        let _g = self.lock.lock().unwrap();
        let mut idx = self.load_index();
        idx.entries.retain(|e| e.path != dest);
        idx.entries.push(entry.clone());
        idx.entries.sort_by(|a, b| b.created.cmp(&a.created));
        self.save_index(&idx)?;
        Ok(entry)
    }

    /// Delete unprotected backups of `game_key` beyond the newest `keep`. Returns deleted ids.
    pub fn apply_retention(&self, game_key: &str, keep: usize) -> Result<Vec<String>> {
        let now = Utc::now();
        let candidates: Vec<BackupEntry> = self
            .list()?
            .into_iter()
            .filter(|e| e.game_key == game_key && !e.is_protected(now))
            .collect(); // newest first
        let mut removed = Vec::new();
        for e in candidates.into_iter().skip(keep) {
            self.delete(&e.id)?;
            removed.push(e.id);
        }
        Ok(removed)
    }

    /// Total bytes used by archives in the vault.
    pub fn usage(&self) -> Result<u64> {
        Ok(self.list()?.iter().filter_map(|e| std::fs::metadata(&e.path).ok()).map(|m| m.len()).sum())
    }
}

#[cfg(test)]
#[path = "vault_tests.rs"]
mod tests;
