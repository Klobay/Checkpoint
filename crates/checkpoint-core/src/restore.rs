//! Restore: plan (where every file goes and what it would replace), apply (safety
//! backup first, atomic writes, stop on first error) and undo.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use chrono::{DateTime, Local, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::archive::{ArchiveFile, ArchiveGame, ArchiveReader};
use crate::detect::{SaveFile, SaveRoot, SaveSet};
use crate::files;
use crate::paths::{expand, PathContext};
use crate::switch::norm;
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

/// A save file on this PC that the backup doesn't have.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanExtra {
    pub template: String,
    /// The save folder it is in, and its path inside it.
    pub folder: PathBuf,
    pub rel: String,
    pub size: u64,
    pub modified: DateTime<Utc>,
}

impl PlanExtra {
    fn path(&self) -> PathBuf {
        self.folder.join(&self.rel)
    }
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
    /// See [`RestorePlan::find_extras`].
    #[serde(default)]
    pub extras: Vec<PlanExtra>,
    /// Remove the extras, so the save folder is exactly what was backed up.
    #[serde(default)]
    pub clear_extras: bool,
}

impl RestorePlan {
    pub fn unresolved(&self) -> bool {
        self.roots.iter().any(|r| r.target.is_none())
    }

    fn dest(&self, item: &PlanItem) -> PathBuf {
        self.roots[item.root].target.as_ref().expect("checked by the caller").join(&item.target_rel)
    }

    /// List the game's save files (`live`) that the backup doesn't have, in the folders it
    /// restores to. A folder the backup knows nothing about is left out of it.
    pub fn find_extras(&mut self, live: &SaveSet) {
        self.list_extras(live);
        let ours: Vec<String> = self.roots.iter().filter_map(|r| Some(norm(r.target.as_ref()?))).collect();
        self.extras.retain(|x| ours.contains(&norm(&x.folder)));
    }

    /// Like [`RestorePlan::find_extras`], in every save folder of the game.
    pub(crate) fn list_extras(&mut self, live: &SaveSet) {
        if self.unresolved() {
            return self.extras.clear();
        }
        let kept: HashSet<String> = self.items.iter().map(|i| norm(&self.dest(i))).collect();
        self.extras = live
            .files
            .iter()
            .filter(|f| !kept.contains(&norm(&f.abs)))
            .map(|f| PlanExtra {
                template: live.roots[f.root].template.clone(),
                folder: live.roots[f.root].path.clone(),
                rel: f.rel.clone(),
                size: f.size,
                modified: f.modified,
            })
            .collect();
    }

    /// Read back every file that would be written. A damaged backup is found here, before
    /// anything on this PC changes.
    pub(crate) fn check(&self, reader: &mut ArchiveReader) -> Result<()> {
        let files = by_place(reader);
        for item in self.items.iter().filter(|i| i.status != FileStatus::Identical) {
            let file = files.get(&(item.root, item.rel.clone())).ok_or_else(|| missing(item))?;
            reader.check(file).map_err(|e| Error::msg(format!("Nothing was changed. {e}")))?;
        }
        Ok(())
    }
}

fn missing(item: &PlanItem) -> Error {
    Error::msg(format!("This backup is incomplete: {} is missing from it. Pick another backup.", item.rel))
}

/// The backup's files by root and path.
fn by_place(reader: &ArchiveReader) -> HashMap<(usize, String), ArchiveFile> {
    reader.manifest.files.iter().map(|f| ((f.root, f.path.clone()), f.clone())).collect()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreOutcome {
    #[serde(default)]
    pub game_key: String,
    pub written: usize,
    pub skipped: usize,
    /// Files removed because the backup doesn't have them.
    #[serde(default)]
    pub removed: usize,
    /// Set when the restore stopped part-way.
    pub failed: Option<String>,
    /// It stopped, and the files that were there before are back.
    #[serde(default)]
    pub put_back: bool,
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
        extras: Vec::new(),
        clear_extras: false,
    })
}

/// Apply a plan. The backup is read back first, then every file that will be replaced or
/// removed is kept in a safety backup (always, when there are any). Each file is written
/// atomically. At the first failure everything is put back as it was, and
/// `RestoreOutcome::failed` says why.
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
    plan.check(&mut reader)?;

    // 1. Safety backup of what will be overwritten or removed.
    let mut safety_backup = None;
    let mut set = SaveSet {
        roots: plan.roots.iter().map(|r| SaveRoot { template: r.template.clone(), path: r.target.clone().unwrap() }).collect(),
        ..Default::default()
    };
    let keep = |set: &mut SaveSet, root: usize, rel: &str, abs: PathBuf| -> Result<()> {
        let Ok(meta) = std::fs::metadata(&abs) else { return Ok(()) };
        if meta.is_file() {
            let modified = meta.modified().map(DateTime::<Utc>::from).unwrap_or_else(|_| Utc::now());
            set.files.push(SaveFile { root, rel: rel.to_string(), size: meta.len(), modified, abs });
        }
        Ok(())
    };
    for i in plan.items.iter().filter(|i| i.status.overwrites()) {
        keep(&mut set, i.root, &i.target_rel, plan.dest(i))?;
    }
    for x in plan.extras.iter().filter(|_| plan.clear_extras) {
        let root = set.roots.iter().position(|r| norm(&r.path) == norm(&x.folder)).unwrap_or_else(|| {
            set.roots.push(SaveRoot { template: x.template.clone(), path: x.folder.clone() });
            set.roots.len() - 1
        });
        keep(&mut set, root, &x.rel, x.path())?;
    }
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
    if !set.files.is_empty() || (safety && registry_before.is_some()) {
        let label = format!("Before restoring the {} backup", plan.created.with_timezone(&Local).format("%Y-%m-%d %H:%M"));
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
    if out.failed.is_some() && undo(&out, vault, platform).is_ok() {
        remove_folders_of(plan, &out.created);
        out.put_back = true;
        out.created.clear();
    }
    Ok(out)
}

/// Delete the folders that removing these files of `plan` left empty.
pub(crate) fn remove_folders_of(plan: &RestorePlan, removed: &[PathBuf]) {
    for root in plan.roots.iter().filter_map(|r| r.target.as_ref()) {
        removed.iter().for_each(|p| files::remove_empty_folders(p, root));
    }
}

/// Write a plan's files (atomically, one by one, skipping identical ones), remove its
/// extras when it says so, then write its registry settings. Stops at the first failure and
/// reports it in `failed`. Every root must have a target.
pub fn write_files(
    plan: &RestorePlan,
    reader: &mut ArchiveReader,
    platform: &dyn Platform,
    progress: &mut dyn FnMut(u64, u64),
) -> RestoreOutcome {
    let mut out =
        RestoreOutcome { game_key: plan.game.key.clone(), written: 0, skipped: 0, removed: 0, failed: None, put_back: false, safety_backup: None, created: vec![] };
    let files = by_place(reader);
    let total = plan.items.len() as u64;
    for (n, item) in plan.items.iter().enumerate() {
        if item.status == FileStatus::Identical {
            out.skipped += 1;
            progress(n as u64 + 1, total);
            continue;
        }
        let dest = plan.dest(item);
        let existed = dest.exists();
        let Some(file) = files.get(&(item.root, item.rel.clone())) else {
            out.failed = Some(missing(item).to_string());
            return out;
        };
        if let Err(e) = reader.extract_to(file, &dest) {
            out.failed = Some(format!("Couldn't write {}. {e}", dest.display()));
            return out;
        }
        if !existed {
            out.created.push(dest);
        }
        out.written += 1;
        progress(n as u64 + 1, total);
    }
    // A mix of two saves is worse than either: one file that can't go stops it all.
    for x in plan.extras.iter().filter(|_| plan.clear_extras) {
        let path = x.path();
        match files::remove(&path) {
            Ok(()) => {
                out.removed += 1;
                files::remove_empty_folders(&path, &x.folder);
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                out.failed = Some(format!("Couldn't remove {}. {}", path.display(), crate::explain::io(&e)));
                return out;
            }
        }
    }

    // Registry.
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
    for p in outcome.created.iter().filter(|p| p.is_file()) {
        files::remove(p)?;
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
