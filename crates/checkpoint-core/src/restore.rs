//! Restore: plan (where every file goes and what it would replace), apply (safety
//! backup first, atomic writes, stop on first error) and undo.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::archive::{ArchiveGame, ArchiveReader};
use crate::detect::{SaveFile, SaveRoot, SaveSet};
use crate::paths::{expand, PathContext};
use crate::platform::Platform;
use crate::vault::{BackupEntry, BackupKind, BackupRequest, Vault};
use crate::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FileStatus {
    /// Not on disk yet.
    New,
    /// Same content already on disk; skipped.
    Identical,
    /// Disk copy is newer than the backup's.
    DiskNewer,
    /// Disk copy is older than the backup's.
    DiskOlder,
    /// Differs, same timestamp (or something else is in the way).
    Different,
}

impl FileStatus {
    pub fn overwrites(&self) -> bool {
        matches!(self, FileStatus::DiskNewer | FileStatus::DiskOlder | FileStatus::Different)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedRoot {
    pub template: String,
    /// Where the root was on the machine that made the backup.
    pub original: String,
    /// Destination on this machine; `None` until the user picks one.
    pub target: Option<PathBuf>,
    /// True when the user chose the destination.
    pub overridden: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanItem {
    pub root: usize,
    /// Path inside the archive.
    pub rel: String,
    /// Path under the target root (differs from `rel` when a Steam account id is remapped).
    pub target_rel: String,
    pub status: FileStatus,
    pub archive_size: u64,
    pub archive_modified: DateTime<Utc>,
    pub disk_size: Option<u64>,
    pub disk_modified: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestorePlan {
    pub archive: PathBuf,
    pub game: ArchiveGame,
    pub label: Option<String>,
    pub created: DateTime<Utc>,
    pub source_machine: String,
    pub roots: Vec<PlannedRoot>,
    pub items: Vec<PlanItem>,
    pub overwrites: usize,
    pub has_registry: bool,
}

impl RestorePlan {
    pub fn unresolved(&self) -> bool {
        self.roots.iter().any(|r| r.target.is_none())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreOutcome {
    pub written: usize,
    pub skipped: usize,
    /// Set when the restore stopped part-way.
    pub failed: Option<String>,
    pub safety_backup: Option<BackupEntry>,
    /// Files that did not exist before the restore (removed again by undo).
    pub created: Vec<PathBuf>,
}

fn sha256_file(p: &Path) -> Option<String> {
    let mut f = std::fs::File::open(p).ok()?;
    let mut h = Sha256::new();
    std::io::copy(&mut f, &mut h).ok()?;
    Some(hex::encode(h.finalize()))
}

/// Steam's 64-bit ID for a 32-bit account id (the `userdata` folder name).
const STEAM_ID64_BASE: u64 = 76_561_197_960_265_728;

/// When restoring `<root>/userdata` (Steam per-account saves) onto a PC with a single
/// different Steam account, move the files under that account. Games that repeat the
/// account inside their save path (`remote/<id>`, as a 32- or 64-bit id) get it there too.
fn remap_steam_user(template: &str, target: &Path, rel: &str) -> String {
    if !template.ends_with("/userdata") {
        return rel.to_string();
    }
    let Some((first, rest)) = rel.split_once('/') else { return rel.to_string() };
    if !first.chars().all(|c| c.is_ascii_digit()) || target.join(first).is_dir() {
        return rel.to_string();
    }
    let accounts: Vec<String> = std::fs::read_dir(target)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| n.chars().all(|c| c.is_ascii_digit()) && n != "0")
                .collect()
        })
        .unwrap_or_default();
    let [only] = accounts.as_slice() else { return rel.to_string() };
    let id64 = |id: &str| id.parse::<u64>().ok().map(|n| (n + STEAM_ID64_BASE).to_string());
    let (old64, new64) = (id64(first), id64(only));
    let rest: Vec<String> = rest
        .split('/')
        .map(|part| {
            if part == first {
                only.clone()
            } else if old64.as_deref() == Some(part) {
                new64.clone().unwrap_or_else(|| part.to_string())
            } else {
                part.to_string()
            }
        })
        .collect();
    format!("{only}/{}", rest.join("/"))
}

/// Build a restore plan. `overrides` maps root index → destination chosen by the user.
pub fn plan(archive: &Path, ctx: &PathContext, overrides: &HashMap<usize, PathBuf>) -> Result<RestorePlan> {
    let reader = ArchiveReader::open(archive)?;
    let m = &reader.manifest;
    let roots: Vec<PlannedRoot> = m
        .roots
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let (target, overridden) = match overrides.get(&i) {
                Some(p) => (Some(p.clone()), true),
                None => (expand(&r.template, ctx).filter(|s| !s.contains('*')).map(PathBuf::from), false),
            };
            PlannedRoot { template: r.template.clone(), original: r.original.clone(), target, overridden }
        })
        .collect();

    let mut items = Vec::with_capacity(m.files.len());
    for f in &m.files {
        let root = &roots[f.root];
        let mut item = PlanItem {
            root: f.root,
            rel: f.path.clone(),
            target_rel: f.path.clone(),
            status: FileStatus::New,
            archive_size: f.size,
            archive_modified: f.modified,
            disk_size: None,
            disk_modified: None,
        };
        if let Some(target) = &root.target {
            item.target_rel = remap_steam_user(&root.template, target, &f.path);
            let dest = target.join(&item.target_rel);
            if let Ok(meta) = std::fs::symlink_metadata(&dest) {
                let disk_mod = meta.modified().map(DateTime::<Utc>::from).ok();
                item.disk_modified = disk_mod;
                if meta.is_file() {
                    item.disk_size = Some(meta.len());
                    item.status = if meta.len() == f.size && sha256_file(&dest).as_deref() == Some(f.sha256.as_str()) {
                        FileStatus::Identical
                    } else {
                        match disk_mod {
                            Some(d) if d.timestamp() > f.modified.timestamp() + 1 => FileStatus::DiskNewer,
                            Some(d) if d.timestamp() + 1 < f.modified.timestamp() => FileStatus::DiskOlder,
                            _ => FileStatus::Different,
                        }
                    };
                } else {
                    item.status = FileStatus::Different;
                }
            }
        }
        items.push(item);
    }
    let overwrites = items.iter().filter(|i| i.status.overwrites()).count();
    Ok(RestorePlan {
        archive: archive.to_path_buf(),
        game: m.game.clone(),
        label: m.label.clone(),
        created: m.created,
        source_machine: m.source.machine.clone(),
        roots,
        items,
        overwrites,
        has_registry: m.registry.is_some(),
    })
}

/// Apply a plan. A safety backup of every file that will be replaced is made first
/// (always, when anything is replaced). Each file is written atomically; the restore
/// stops at the first failure and reports it in `RestoreOutcome::failed`.
/// `progress(done_files, total_files)`.
pub fn apply(
    plan: &RestorePlan,
    vault: &Vault,
    platform: &dyn Platform,
    safety: bool,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<RestoreOutcome> {
    if let Some(r) = plan.roots.iter().find(|r| r.target.is_none()) {
        return Err(Error::msg(format!("Choose where to restore {} before continuing.", r.template)));
    }
    let mut reader = ArchiveReader::open(&plan.archive)?;
    let target = |item: &PlanItem| plan.roots[item.root].target.as_ref().unwrap().join(&item.target_rel);

    // 1. Safety backup of what will be overwritten.
    let mut safety_backup = None;
    let replaced: Vec<&PlanItem> = plan.items.iter().filter(|i| i.status.overwrites() && target(i).is_file()).collect();
    let registry_before = if plan.has_registry {
        reader.manifest.registry.as_ref().and_then(|r| r.as_object()).map(|keys| {
            let mut out = serde_json::Map::new();
            for k in keys.keys() {
                if let Some(serde_json::Value::Object(v)) = platform.reg_export(k) {
                    out.extend(v);
                }
            }
            serde_json::Value::Object(out)
        })
    } else {
        None
    };
    let registry_before = registry_before.filter(|v| v.as_object().is_some_and(|o| !o.is_empty()));
    if (safety || !replaced.is_empty()) && (!replaced.is_empty() || registry_before.is_some()) {
        let mut set = SaveSet {
            roots: plan
                .roots
                .iter()
                .map(|r| SaveRoot { template: r.template.clone(), path: r.target.clone().unwrap() })
                .collect(),
            ..Default::default()
        };
        for i in &replaced {
            let abs = target(i);
            let meta = std::fs::metadata(&abs)?;
            set.files.push(SaveFile {
                root: i.root,
                rel: i.target_rel.clone(),
                size: meta.len(),
                modified: meta.modified().map(DateTime::<Utc>::from).unwrap_or_else(|_| Utc::now()),
                abs,
            });
        }
        let label = format!("Before restoring the {} backup", plan.created.format("%Y-%m-%d %H:%M"));
        let entry = vault.backup(
            BackupRequest {
                game: plan.game.clone(),
                saves: &set,
                label: Some(label),
                kind: BackupKind::Safety,
                machine: platform.machine_name(),
                store: "local".into(),
                registry: registry_before,
                slot: None,
                while_playing: false,
            },
            &mut |_, _| {},
        )?;
        safety_backup = Some(entry);
    }

    let mut out = write_files(plan, &mut reader, platform, progress);
    out.safety_backup = safety_backup;
    Ok(out)
}

/// Write a plan's files (atomically, one by one, skipping identical ones), then its
/// registry settings. Stops at the first failure and reports it in `failed`.
/// Every root must have a target.
pub fn write_files(
    plan: &RestorePlan,
    reader: &mut ArchiveReader,
    platform: &dyn Platform,
    progress: &mut dyn FnMut(u64, u64),
) -> RestoreOutcome {
    let mut out = RestoreOutcome { written: 0, skipped: 0, failed: None, safety_backup: None, created: vec![] };
    let Some(missing) = plan.roots.iter().find(|r| r.target.is_none()) else {
        return write_all(plan, reader, platform, progress, out);
    };
    out.failed = Some(format!("Choose where to restore {} before continuing.", missing.template));
    out
}

fn write_all(
    plan: &RestorePlan,
    reader: &mut ArchiveReader,
    platform: &dyn Platform,
    progress: &mut dyn FnMut(u64, u64),
    mut out: RestoreOutcome,
) -> RestoreOutcome {
    let target = |item: &PlanItem| plan.roots[item.root].target.as_ref().unwrap().join(&item.target_rel);
    let total = plan.items.len() as u64;
    for (n, item) in plan.items.iter().enumerate() {
        if item.status == FileStatus::Identical {
            out.skipped += 1;
            progress(n as u64 + 1, total);
            continue;
        }
        let dest = target(item);
        let existed = dest.exists();
        let Some(file) = reader.manifest.files.iter().find(|f| f.root == item.root && f.path == item.rel).cloned() else {
            out.failed = Some(format!(
                "This backup is incomplete: {} is missing from it. Pick another backup. Details: missing entry",
                item.rel
            ));
            return out;
        };
        if let Err(e) = reader.extract_to(&file, &dest) {
            out.failed = Some(format!("Couldn't write {}. {e}", dest.display()));
            return out;
        }
        if !existed {
            out.created.push(dest);
        }
        out.written += 1;
        progress(n as u64 + 1, total);
    }

    // 3. Registry.
    if let Some(reg) = &reader.manifest.registry {
        if let Err(e) = platform.reg_import(reg) {
            out.failed = Some(format!(
                "The files were restored, but the game's settings in the Windows registry weren't. The game will \
                 still run; some settings may be reset. Details: {e}"
            ));
        }
    }
    out
}

/// Undo a restore: remove files it created and put the safety backup's files back
/// exactly where they were.
pub fn undo(outcome: &RestoreOutcome, vault: &Vault, platform: &dyn Platform) -> Result<()> {
    for p in &outcome.created {
        if p.is_file() {
            std::fs::remove_file(p)?;
        }
    }
    let Some(safety) = &outcome.safety_backup else { return Ok(()) };
    let path = if safety.path.is_file() { safety.path.clone() } else { vault.get(&safety.id)?.path };
    let mut reader = ArchiveReader::open(&path)?;
    let roots = reader.manifest.roots.clone();
    for f in reader.manifest.files.clone() {
        let dest = PathBuf::from(&roots[f.root].original).join(&f.path);
        reader.extract_to(&f, &dest)?;
    }
    if let Some(reg) = &reader.manifest.registry {
        platform.reg_import(reg)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "restore_tests.rs"]
mod tests;
