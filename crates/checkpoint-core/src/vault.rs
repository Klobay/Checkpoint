//! The vault: where backups live. Each backup is a `.checkpoint` archive in
//! `<vault>/<game-slug>/`. `index.json` caches metadata and user edits (labels,
//! pins); it is rebuilt from the archives when missing or out of date.
//!
//! File contents are kept once in `<vault>/objects` (see [`crate::objects`]); each
//! version's archive holds only its manifest. Older vaults held full archives:
//! [`Vault::compact`] converts them.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::archive::{self, ArchiveGame, ArchiveMeta, ArchiveReader, ArchiveSource};
use crate::objects::{self, ObjectStore};
use crate::detect::SaveSet;
use crate::{Error, Result};

const INDEX: &str = "index.json";
const SLOTS: &str = "slots.json";
/// Every game starts with this save; backups made before saves existed belong to it.
pub const MAIN_SLOT: &str = "main";
pub const MAIN_SLOT_NAME: &str = "Main save";

fn main_slot() -> String {
    MAIN_SLOT.to_string()
}
pub const SAFETY_PIN_DAYS: i64 = 30;
/// Objects touched this recently are never cleaned up: a backup may be about to use them.
const CLEANUP_GRACE: std::time::Duration = std::time::Duration::from_secs(60 * 60);
/// Beyond the newest automatic versions, one a day is kept for this many days.
const DAILY_DAYS: i64 = 7;
/// Backups made while playing that are kept per save: they are for undoing the last hour,
/// the backup made on closing the game is the one that lasts.
pub const PLAYING_KEPT: usize = 4;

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
    /// The save (slot) this backup belongs to.
    #[serde(default = "main_slot")]
    pub slot: String,
    /// Made while the game was running; only the newest few of these are kept.
    #[serde(default)]
    pub while_playing: bool,
}

/// One of a game's named saves. Its current state is its newest backup.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Slot {
    pub id: String,
    pub name: String,
    pub created: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SlotState {
    /// The save that is in the game's folder now ("Playing now").
    pub active: String,
    pub slots: Vec<Slot>,
    /// Set by a switch until the game has been played (or the user answered).
    #[serde(default)]
    pub switched: Option<SwitchMark>,
    /// The folder changed in a way Checkpoint can't place; the user decides.
    #[serde(default)]
    pub review: bool,
    /// The folder as a restore or switch left it: same content as a backup, new dates.
    #[serde(default)]
    pub settled: Option<Settled>,
    /// The newest time the game was seen being played.
    #[serde(default)]
    pub last_session: Option<PlaySession>,
    /// A cloud (the game's or its launcher's) once put back a save the player switched
    /// away from: switching warns about it.
    #[serde(default)]
    pub cloud_replaced: bool,
    /// Set while a switch writes the files of this save: still there after a power cut or
    /// a crash, when the folder holds a mix of two saves.
    #[serde(default)]
    pub unfinished: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaySession {
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
}

/// A save folder whose files match backup `backup` but carry new dates (restored
/// files get today's date). Its fingerprint then counts as backed up.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settled {
    pub backup: String,
    pub fingerprint: String,
}

/// Left on a game by a switch: when, to which save, and whether it was played since.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SwitchMark {
    pub at: DateTime<Utc>,
    pub to: String,
    pub played: bool,
}

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
struct GameSlots {
    active: Option<String>,
    slots: Vec<Slot>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    switched: Option<SwitchMark>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    review: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    settled: Option<Settled>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    last_session: Option<PlaySession>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    cloud_replaced: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    unfinished: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct SlotsFile {
    games: BTreeMap<String, GameSlots>,
}

impl BackupEntry {
    /// Retention never deletes protected backups.
    pub fn is_protected(&self, now: DateTime<Utc>) -> bool {
        self.pinned || self.pinned_until.is_some_and(|u| u > now)
    }
}

/// What one game's history takes on disk.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameStorage {
    pub game_key: String,
    pub title: String,
    pub versions: usize,
    pub bytes: u64,
}

/// Which of one game's versions thinning removes (ids). `entries` newest first.
/// Never removed: backups made by hand or imported, pinned ones, safety copies still
/// within their 30 days, and the newest backup of each save. Of the automatic ones
/// (and expired safety copies), per save the newest `keep` stay, plus the newest of
/// each day for the last week; others go. Backups made while playing count apart: the
/// newest [`PLAYING_KEPT`] stay.
pub fn thin(entries: &[BackupEntry], keep: usize, now: DateTime<Utc>) -> Vec<String> {
    let mut per_slot: BTreeMap<&str, Vec<&BackupEntry>> = BTreeMap::new();
    for e in entries {
        per_slot.entry(e.slot.as_str()).or_default().push(e);
    }
    let mut dropped = Vec::new();
    for list in per_slot.into_values() {
        let newest = list[0].id.as_str();
        let (playing, automatic): (Vec<&BackupEntry>, Vec<&BackupEntry>) = list
            .iter()
            .copied()
            .filter(|e| matches!(e.kind, BackupKind::Scheduled | BackupKind::Safety) && !e.is_protected(now))
            .partition(|e| e.while_playing);
        dropped.extend(playing.into_iter().skip(PLAYING_KEPT).filter(|e| e.id != newest).map(|e| e.id.clone()));
        let mut seen = HashSet::new();
        for e in automatic.into_iter().skip(keep).filter(|e| e.id != newest) {
            let days = (now - e.created).num_days();
            let day = (1..DAILY_DAYS).contains(&days).then_some(days);
            if !day.is_some_and(|d| seen.insert(d)) {
                dropped.push(e.id.clone());
            }
        }
    }
    dropped
}

pub struct BackupRequest<'a> {
    pub game: ArchiveGame,
    pub saves: &'a SaveSet,
    pub label: Option<String>,
    pub kind: BackupKind,
    pub machine: String,
    pub store: String,
    pub registry: Option<serde_json::Value>,
    /// Save to put the backup in; `None` means the game's active save.
    pub slot: Option<String>,
    pub while_playing: bool,
}

/// How often [`Vault::backup_calm`] tries, and how long it waits in between.
#[derive(Debug, Clone, Copy)]
pub struct Calm {
    pub tries: u32,
    pub pause: std::time::Duration,
}

/// What [`Vault::check`] found.
#[derive(Debug, Default, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckReport {
    pub checked: usize,
    /// Damaged backups made whole again from the second place.
    pub mended: usize,
    /// Backups that can't be restored completely.
    pub damaged: Vec<BackupEntry>,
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

/// Like [`fingerprint`], with exact times: tells apart two writes in the same second.
pub fn exact_state(saves: &SaveSet) -> Vec<(String, String, u64, DateTime<Utc>)> {
    let mut rows: Vec<_> = saves.files.iter().map(|f| (saves.roots[f.root].template.clone(), f.rel.clone(), f.size, f.modified)).collect();
    rows.sort();
    rows
}

/// The save folder (fingerprint `fp`) holds what `latest` holds: same dates, or
/// the same content left by a restore or switch (`settled`).
pub fn in_step(latest: &BackupEntry, settled: Option<&Settled>, fp: &str) -> bool {
    latest.fingerprint == fp || settled.is_some_and(|s| s.backup == latest.id && s.fingerprint == fp)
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
    lock: Arc<Mutex<()>>,
}

/// One lock per folder, shared by everything in Checkpoint that opens it. Each change to
/// the index or the save names reads the file, changes it and writes it back; without
/// this, two at once would drop one of them.
fn lock_for(root: &Path) -> Arc<Mutex<()>> {
    static LOCKS: LazyLock<Mutex<HashMap<String, Arc<Mutex<()>>>>> = LazyLock::new(Default::default);
    let key = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf()).to_string_lossy().to_lowercase();
    LOCKS.lock().unwrap_or_else(|e| e.into_inner()).entry(key).or_default().clone()
}

/// The version of `path` before the newest one, kept beside it.
fn previous_of(path: &Path) -> PathBuf {
    path.with_extension("json.previous")
}

/// The file's contents, or those of its previous version when it isn't there or is
/// damaged; `None` when both are (it is then built anew). A file that is there but can't be
/// read now is an error, or it would be overwritten.
fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<Option<T>> {
    for file in [path, &previous_of(path)] {
        match crate::files::retry(|| std::fs::read(file)) {
            Ok(bytes) => {
                if let Ok(value) = serde_json::from_slice(&bytes) {
                    return Ok(Some(value));
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
    }
    Ok(None)
}

/// Replace a file in one step, so a crash or power cut leaves the old or the new one.
fn write_json(path: &Path, value: &impl Serialize) -> Result<()> {
    use std::io::Write;
    let tmp = path.with_extension("json.partial");
    let mut f = std::fs::File::create(&tmp)?;
    f.write_all(&serde_json::to_vec_pretty(value)?)?;
    f.sync_all()?;
    drop(f);
    if path.is_file() {
        let _ = std::fs::rename(path, previous_of(path));
    }
    Ok(crate::files::replace(&tmp, path)?)
}

impl Vault {
    /// Open (and create if needed) a vault. Fails clearly when the folder's drive
    /// or parent folder is not available.
    pub fn open(root: &Path) -> Result<Vault> {
        if !root.is_dir() {
            let parent_ok = root.parent().is_some_and(|p| p.is_dir());
            if !parent_ok {
                return Err(Error::msg(format!(
                    "The backups folder {} isn't available. Is the drive connected? You can pick another folder in Settings.",
                    root.display()
                )));
            }
            std::fs::create_dir_all(root)?;
        }
        Ok(Vault { root: root.to_path_buf(), lock: lock_for(root) })
    }

    fn locked(&self) -> MutexGuard<'_, ()> {
        self.lock.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn objects(&self) -> ObjectStore {
        ObjectStore::new(self.root.join(objects::DIR))
    }

    /// Every version archive on disk, readable or not.
    fn archive_files(&self) -> Result<HashSet<PathBuf>> {
        let mut out = HashSet::new();
        for game_dir in std::fs::read_dir(&self.root)?.flatten() {
            if game_dir.file_name() == objects::DIR || !game_dir.file_type().is_ok_and(|t| t.is_dir()) {
                continue;
            }
            let files = std::fs::read_dir(game_dir.path())?.flatten().map(|f| f.path());
            out.extend(files.filter(|p| p.extension().is_some_and(|e| e == archive::EXTENSION)));
        }
        Ok(out)
    }

    // `load_*`, `save_*`, `sync`, `state_of`, `store_slots` and `remove_entry` are called
    // with the lock held.

    fn load_index(&self) -> Result<Index> {
        let mut idx: Index = read_json(&self.root.join(INDEX))?.unwrap_or_default();
        for e in &mut idx.entries {
            e.path = self.root.join(&e.path);
        }
        Ok(idx)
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
        write_json(&self.root.join(INDEX), &rel)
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
            slot: m.slot.clone().unwrap_or_else(main_slot),
            while_playing: m.while_playing,
        })
    }

    /// Bring the index in line with the archives on disk.
    fn sync(&self) -> Result<Index> {
        let mut idx = self.load_index()?;
        let on_disk = self.archive_files()?;
        let before = idx.entries.len();
        // The second look is for a game folder that is a link to somewhere else.
        idx.entries.retain(|e| on_disk.contains(&e.path) || e.path.is_file());
        let mut changed = before != idx.entries.len();
        let known: HashSet<PathBuf> = idx.entries.iter().map(|e| e.path.clone()).collect();
        for e in on_disk.difference(&known).filter_map(|p| Self::entry_from_archive(p).ok()) {
            idx.entries.push(e);
            changed = true;
        }
        idx.entries.sort_by(|a, b| b.created.cmp(&a.created));
        if changed || !self.root.join(INDEX).exists() {
            self.save_index(&idx)?;
        }
        Ok(idx)
    }

    /// All backups, newest first.
    pub fn list(&self) -> Result<Vec<BackupEntry>> {
        let _g = self.locked();
        Ok(self.sync()?.entries)
    }

    pub fn get(&self, id: &str) -> Result<BackupEntry> {
        self.list()?.into_iter().find(|e| e.id == id).ok_or_else(|| Error::msg("That backup no longer exists."))
    }

    fn edit(&self, id: &str, f: impl FnOnce(&mut BackupEntry)) -> Result<BackupEntry> {
        let _g = self.locked();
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

    /// Delete a version, then the files no other version uses. The only backup of a save
    /// that isn't being played is that save: it goes with [`Vault::delete_slot`].
    pub fn delete(&self, id: &str) -> Result<()> {
        let all = self.list()?;
        if let Some(e) = all.iter().find(|e| e.id == id && e.kind != BackupKind::Safety) {
            let state = self.slots(&e.game_key)?;
            let others = all.iter().any(|x| x.id != e.id && x.game_key == e.game_key && x.slot == e.slot && x.kind != BackupKind::Safety);
            if !others && e.slot != state.active {
                let name = state.slots.iter().find(|s| s.id == e.slot).map_or("that save", |s| s.name.as_str());
                return Err(Error::msg(format!("This is the only backup of {name}, so {name} would be gone with it. To remove it, delete the save itself.")));
            }
        }
        self.remove(id)?;
        self.gc()?;
        Ok(())
    }

    /// Delete a version's archive and index entry (its files stay until [`Vault::gc`]).
    fn remove(&self, id: &str) -> Result<()> {
        let _g = self.locked();
        self.remove_entry(id)
    }

    fn remove_entry(&self, id: &str) -> Result<()> {
        let mut idx = self.sync()?;
        let Some(pos) = idx.entries.iter().position(|e| e.id == id) else { return Ok(()) };
        let e = idx.entries.remove(pos);
        if e.path.exists() {
            crate::files::remove(&e.path)?;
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
        let state = self.slots(&req.game.key)?;
        let slot = req.slot.clone().unwrap_or_else(|| state.active.clone());
        let slot_name = state.slots.iter().find(|s| s.id == slot).map(|s| s.name.clone());
        let created = Utc::now();
        let id = uuid::Uuid::new_v4().simple().to_string();
        let dir = self.root.join(slug(&req.game.title));
        let path = dir.join(format!("{}-{}.{}", created.format("%Y%m%d-%H%M%S"), &id[..8], archive::EXTENSION));
        let fp = fingerprint(req.saves);
        let m = archive::write_stored_archive(
            &path,
            ArchiveMeta {
                game: req.game.clone(),
                label: req.label.clone(),
                source: ArchiveSource { machine: req.machine.clone(), store: req.store.clone() },
                registry: req.registry.clone(),
                kind: Some(req.kind.as_str().to_string()),
                fingerprint: Some(fp.clone()),
                slot: Some(slot.clone()),
                slot_name,
                while_playing: req.while_playing,
            },
            req.saves,
            &self.objects(),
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
            slot,
            while_playing: req.while_playing,
        };
        let _g = self.locked();
        let mut idx = self.load_index()?;
        idx.entries.retain(|e| e.path != entry.path);
        idx.entries.insert(0, entry.clone());
        self.save_index(&idx)?;
        Ok(entry)
    }

    /// Back up files a running game may be writing. `reread` lists them again afterwards:
    /// if anything changed meanwhile, the backup could hold half a save, so it is deleted
    /// and `None` is returned.
    pub fn backup_steady(
        &self,
        req: BackupRequest<'_>,
        reread: &dyn Fn() -> SaveSet,
        progress: &mut dyn FnMut(u64, u64),
    ) -> Result<Option<BackupEntry>> {
        let before = exact_state(req.saves);
        let entry = self.backup(req, progress)?;
        if exact_state(&reread()) == before {
            return Ok(Some(entry));
        }
        self.remove(&entry.id)?;
        Ok(None)
    }

    /// Back up files that may be changing. `read` lists them: when they changed while they
    /// were being read, or one couldn't be read, everything is done again after a pause. The
    /// last try is kept as it is. Returns the backup and the files it holds.
    pub fn backup_calm(
        &self,
        request: &dyn for<'a> Fn(&'a SaveSet) -> BackupRequest<'a>,
        read: &dyn Fn() -> SaveSet,
        calm: Calm,
        progress: &mut dyn FnMut(u64, u64),
    ) -> Result<(BackupEntry, SaveSet)> {
        let mut saves = read();
        let mut left = calm.tries;
        loop {
            left = left.saturating_sub(1);
            let result = self.backup(request(&saves), progress);
            let now = read();
            match result {
                Ok(entry) if left == 0 || exact_state(&now) == exact_state(&saves) => return Ok((entry, saves)),
                Ok(entry) => self.remove(&entry.id)?,
                Err(e) if left == 0 || now.is_empty() => return Err(e),
                Err(_) => {}
            }
            std::thread::sleep(calm.pause);
            saves = read();
        }
    }

    /// The game was closed and its newest backup already holds everything: it is what the
    /// session ended with, so it is kept like the backup made on closing.
    pub fn keep_last_of_session(&self, game_key: &str) -> Result<()> {
        let active = self.slots(game_key)?.active;
        match self.latest_in_slot(game_key, &active)? {
            Some(e) if e.while_playing => self.edit(&e.id, |e| e.while_playing = false).map(|_| ()),
            _ => Ok(()),
        }
    }

    /// Copy an external archive into the vault, as a backup of `game` (`None`: the game it
    /// says it is of). Returns the existing entry when an identical archive (same game,
    /// creation time and fingerprint) is already there.
    pub fn import(&self, path: &Path, game: Option<&ArchiveGame>) -> Result<BackupEntry> {
        let m = ArchiveReader::open(path)?.manifest;
        let key = game.map_or(&m.game.key, |g| &g.key);
        let fp = m.fingerprint.as_deref().unwrap_or_default();
        let same = |e: &BackupEntry| e.path == path || (e.game_key == *key && e.created == m.created && e.fingerprint == fp);
        match self.list()?.into_iter().find(same) {
            Some(e) => Ok(e),
            None => self.add_archive(path, game, None),
        }
    }

    /// Copy an external archive into save `slot` of `game`, as a backup of its own: other
    /// saves keep theirs, even when it is the same.
    pub fn import_as(&self, path: &Path, game: &ArchiveGame, slot: &str) -> Result<BackupEntry> {
        self.add_archive(path, Some(game), Some(slot))
    }

    fn add_archive(&self, path: &Path, game: Option<&ArchiveGame>, slot: Option<&str>) -> Result<BackupEntry> {
        let mut m = ArchiveReader::open(path)?.manifest;
        if let Some(g) = game {
            m.game = g.clone();
        }
        let name = match slot {
            Some(id) => self.slots(&m.game.key)?.slots.into_iter().find(|s| s.id == id).map(|s| s.name),
            None => None,
        };
        let dir = self.root.join(slug(&m.game.title));
        std::fs::create_dir_all(&dir)?;
        let id = uuid::Uuid::new_v4().simple().to_string();
        let dest = dir.join(format!("{}-{}.{}", m.created.format("%Y%m%d-%H%M%S"), &id[..8], archive::EXTENSION));
        let tmp = dest.with_extension("partial");
        // A version from another history folder brings its files along.
        archive::write_standalone(path, &tmp)?;
        crate::files::replace(&tmp, &dest)?;
        // Keep its files once, like every other version. Each is checked on the way.
        let taken = archive::take_in(&dest, &self.objects(), |new| {
            new.game = m.game.clone();
            if new.kind.as_deref() != Some(BackupKind::Safety.as_str()) {
                new.kind = Some(BackupKind::Imported.as_str().into());
            }
            if let Some(slot) = slot {
                new.slot = Some(slot.to_string());
                new.slot_name = name;
            }
        });
        if let Err(e) = taken {
            let _ = std::fs::remove_file(&dest);
            return Err(e);
        }
        let mut entry = Self::entry_from_archive(&dest)?;
        entry.id = id;
        let _g = self.locked();
        let mut idx = self.load_index()?;
        idx.entries.retain(|e| e.path != dest);
        idx.entries.push(entry.clone());
        idx.entries.sort_by(|a, b| b.created.cmp(&a.created));
        self.save_index(&idx)?;
        Ok(entry)
    }

    /// Thin out `game_key`'s versions (see [`thin`]) and clean up. Returns deleted ids.
    /// First the newest version of every save that loses versions is read back and
    /// checked; if that fails, nothing is removed and the error is returned.
    pub fn apply_retention(&self, game_key: &str, keep: usize) -> Result<Vec<String>> {
        let mine: Vec<BackupEntry> = self.list()?.into_iter().filter(|e| e.game_key == game_key).collect();
        let removed = thin(&mine, keep, Utc::now());
        let mut checked = HashSet::new();
        for id in &removed {
            let Some(slot) = mine.iter().find(|e| &e.id == id).map(|e| e.slot.as_str()) else { continue };
            if !checked.insert(slot) {
                continue;
            }
            let newest = mine.iter().find(|e| e.slot == slot).expect("slot has versions");
            ArchiveReader::open(&newest.path).and_then(|mut r| r.verify()).map_err(|e| {
                Error::msg(format!("Older backups were kept because the newest one couldn't be read back. {e}"))
            })?;
        }
        for id in &removed {
            self.remove(id)?;
        }
        if !removed.is_empty() {
            self.gc()?;
        }
        Ok(removed)
    }

    /// Delete stored files that no version uses. Skipped entirely when any version
    /// can't be read, since its files can't be told apart. Returns bytes freed.
    pub fn gc(&self) -> Result<u64> {
        let mut used = HashSet::new();
        let Ok(files) = self.archive_files() else { return Ok(0) };
        for path in files {
            let Ok(r) = ArchiveReader::open(&path) else { return Ok(0) };
            if r.is_stored() {
                used.extend(r.manifest.files.iter().map(|f| f.sha256.to_lowercase()));
            }
        }
        self.objects().gc(&used, CLEANUP_GRACE)
    }

    /// Read every backup back and check it. A damaged one is made whole again from `second`
    /// (the second place) when the file is still good there. `progress(done, total)`.
    pub fn check(&self, second: Option<&Vault>, progress: &mut dyn FnMut(usize, usize)) -> Result<CheckReport> {
        let mut report = CheckReport::default();
        let objects = self.objects();
        // File contents shared by several backups are read once: `Some(mended)` when good now.
        let mut seen: HashMap<String, Option<bool>> = HashMap::new();
        let all = self.list()?;
        for (n, entry) in all.iter().enumerate() {
            progress(n, all.len());
            let mut mended = false;
            if ArchiveReader::open(&entry.path).is_err() {
                let copy = second.and_then(|s| Some(s.root.join(self.relative(entry)?))).filter(|p| ArchiveReader::open(p).is_ok());
                mended = copy.is_some_and(|p| {
                    let tmp = entry.path.with_extension("checkpoint.partial");
                    std::fs::copy(p, &tmp).and_then(|_| crate::files::replace(&tmp, &entry.path)).is_ok()
                });
            }
            let good = match ArchiveReader::open(&entry.path) {
                // Deleted meanwhile.
                Err(_) if !entry.path.is_file() => continue,
                Err(_) => false,
                Ok(mut r) if !r.is_stored() => r.verify().is_ok(),
                Ok(r) => r.manifest.files.iter().map(|f| f.sha256.to_lowercase()).collect::<HashSet<_>>().into_iter().fold(true, |good, hash| {
                    let state = *seen.entry(hash.clone()).or_insert_with(|| {
                        if objects.is_intact(&hash) {
                            return Some(false);
                        }
                        let there = second.map(|s| s.objects()).filter(|o| o.is_intact(&hash))?;
                        let put = there.open(&hash).and_then(|mut f| objects.put_reader(&mut f));
                        put.is_ok().then_some(true)
                    });
                    mended |= state == Some(true);
                    good && state.is_some()
                }),
            };
            report.checked += 1;
            if !good {
                report.damaged.push(entry.clone());
            } else if mended {
                report.mended += 1;
            }
        }
        Ok(report)
    }

    /// Convert versions saved as full archives (by older versions of Checkpoint) so
    /// their files are kept once. A version that fails its checks stays as it is.
    /// Returns how many were converted.
    pub fn compact(&self) -> Result<usize> {
        let objects = self.objects();
        let mut converted = 0;
        for e in self.list()? {
            if archive::convert_to_stored(&e.path, &objects).unwrap_or(false) {
                converted += 1;
            }
        }
        Ok(converted)
    }

    /// What each game's history takes on disk, biggest first. A file shared by
    /// two games counts for both.
    pub fn storage(&self) -> Result<Vec<GameStorage>> {
        let objects = self.objects();
        let mut games: BTreeMap<String, (GameStorage, HashSet<String>)> = BTreeMap::new();
        for e in self.list()? {
            let (g, hashes) = games.entry(e.game_key.clone()).or_insert_with(|| {
                (GameStorage { game_key: e.game_key.clone(), title: e.title.clone(), versions: 0, bytes: 0 }, HashSet::new())
            });
            g.versions += 1;
            g.bytes += std::fs::metadata(&e.path).map(|m| m.len()).unwrap_or(0);
            if let Ok(r) = ArchiveReader::open(&e.path) {
                if r.is_stored() {
                    hashes.extend(r.manifest.files.iter().map(|f| f.sha256.to_lowercase()));
                }
            }
        }
        let mut out: Vec<GameStorage> = games
            .into_values()
            .map(|(mut g, hashes)| {
                g.bytes += objects.sizes(&hashes);
                g
            })
            .collect();
        out.sort_by(|a, b| b.bytes.cmp(&a.bytes));
        Ok(out)
    }

    /// Convert old versions, thin every game and clean up. Returns bytes freed.
    pub fn free_up_space(&self, keep: usize) -> Result<u64> {
        let before = self.usage()?;
        self.compact()?;
        let mut keys: Vec<String> = self.list()?.into_iter().map(|e| e.game_key).collect();
        keys.sort();
        keys.dedup();
        for key in keys {
            // A game whose newest version fails its check keeps everything; the others still go.
            let _ = self.apply_retention(&key, keep);
        }
        self.gc()?;
        Ok(before.saturating_sub(self.usage()?))
    }

    fn load_slots(&self) -> Result<SlotsFile> {
        Ok(read_json(&self.root.join(SLOTS))?.unwrap_or_default())
    }

    fn store_slots(&self, key: &str, state: &SlotState) -> Result<()> {
        let mut file = self.load_slots()?;
        file.games.insert(
            key.to_string(),
            GameSlots {
                active: Some(state.active.clone()),
                slots: state.slots.clone(),
                switched: state.switched.clone(),
                review: state.review,
                settled: state.settled.clone(),
                last_session: state.last_session.clone(),
                cloud_replaced: state.cloud_replaced,
                unfinished: state.unfinished.clone(),
            },
        );
        write_json(&self.root.join(SLOTS), &file)
    }

    /// The game's saves and which one is active. Saves are named from `slots.json`;
    /// saves known only from archives (e.g. after the file was lost) are named from
    /// the newest archive's slot name.
    pub fn slots(&self, game_key: &str) -> Result<SlotState> {
        let _g = self.locked();
        self.state_of(game_key)
    }

    fn state_of(&self, game_key: &str) -> Result<SlotState> {
        let entries: Vec<BackupEntry> = self.sync()?.entries.into_iter().filter(|e| e.game_key == game_key).collect();
        let stored = self.load_slots()?.games.remove(game_key).unwrap_or_default();
        Ok(Self::resolve_slots(&entries, stored))
    }

    /// Saves of every game that has backups or saved slot names, from one vault listing
    /// (`entries` as returned by [`Vault::list`]).
    pub fn all_slots(&self, entries: &[BackupEntry]) -> std::collections::HashMap<String, SlotState> {
        let mut file = {
            let _g = self.locked();
            self.load_slots().unwrap_or_default()
        };
        let mut keys: Vec<String> = entries.iter().map(|e| e.game_key.clone()).collect();
        keys.extend(file.games.keys().cloned());
        keys.sort();
        keys.dedup();
        keys.into_iter()
            .map(|k| {
                let mine: Vec<BackupEntry> = entries.iter().filter(|e| e.game_key == k).cloned().collect();
                let state = Self::resolve_slots(&mine, file.games.remove(&k).unwrap_or_default());
                (k, state)
            })
            .collect()
    }

    /// `entries`: one game's backups, newest first.
    fn resolve_slots(entries: &[BackupEntry], stored: GameSlots) -> SlotState {
        let mut slots = stored.slots;
        // Oldest first, so slot creation order follows the history.
        for e in entries.iter().rev() {
            if slots.iter().any(|s| s.id == e.slot) {
                continue;
            }
            let name = if e.slot == MAIN_SLOT {
                MAIN_SLOT_NAME.to_string()
            } else {
                entries
                    .iter()
                    .filter(|x| x.slot == e.slot)
                    .find_map(|x| ArchiveReader::open(&x.path).ok().and_then(|r| r.manifest.slot_name))
                    .unwrap_or_else(|| "Save".into())
            };
            slots.push(Slot { id: e.slot.clone(), name, created: e.created });
        }
        if slots.is_empty() {
            slots.push(Slot { id: main_slot(), name: MAIN_SLOT_NAME.into(), created: Utc::now() });
        }
        slots.sort_by_key(|s| (s.id != MAIN_SLOT, s.created));
        let active = stored
            .active
            .filter(|a| slots.iter().any(|s| &s.id == a))
            .or_else(|| entries.iter().find(|e| e.kind != BackupKind::Safety).map(|e| e.slot.clone()))
            .unwrap_or_else(|| slots[0].id.clone());
        SlotState {
            active,
            slots,
            switched: stored.switched,
            review: stored.review,
            settled: stored.settled,
            last_session: stored.last_session,
            cloud_replaced: stored.cloud_replaced,
            unfinished: stored.unfinished,
        }
    }

    fn update_state(&self, game_key: &str, f: impl FnOnce(&mut SlotState)) -> Result<()> {
        let _g = self.locked();
        let mut state = self.state_of(game_key)?;
        f(&mut state);
        self.store_slots(game_key, &state)
    }

    /// A switch to `to` starts writing files (`None`: it was undone, or isn't finished).
    pub fn mark_unfinished(&self, game_key: &str, to: Option<&str>) -> Result<()> {
        self.update_state(game_key, |s| s.unfinished = to.map(String::from))
    }

    /// Games whose last switch was cut off.
    pub fn unfinished(&self) -> Result<Vec<String>> {
        let _g = self.locked();
        Ok(self.load_slots()?.games.into_iter().filter(|(_, g)| g.unfinished.is_some()).map(|(k, _)| k).collect())
    }

    /// The game was just switched to `to` and hasn't been played since.
    pub fn mark_switched(&self, game_key: &str, to: &str) -> Result<()> {
        self.update_state(game_key, |s| {
            s.active = to.to_string();
            s.unfinished = None;
            s.switched = Some(SwitchMark { at: Utc::now(), to: to.to_string(), played: false });
            s.review = false;
        })
    }

    /// The game was seen running after the last switch.
    pub fn mark_played(&self, game_key: &str) -> Result<()> {
        self.update_state(game_key, |s| {
            if let Some(m) = &mut s.switched {
                m.played = true;
            }
        })
    }

    pub fn clear_switch(&self, game_key: &str) -> Result<()> {
        self.update_state(game_key, |s| s.switched = None)
    }

    pub fn set_review(&self, game_key: &str, review: bool) -> Result<()> {
        self.update_state(game_key, |s| s.review = review)
    }

    /// Keep the newest play session of a game.
    pub fn mark_cloud_replaced(&self, game_key: &str) -> Result<()> {
        self.update_state(game_key, |s| s.cloud_replaced = true)
    }

    pub fn record_session(&self, game_key: &str, start: DateTime<Utc>, end: DateTime<Utc>) -> Result<()> {
        self.update_state(game_key, |s| s.last_session = Some(PlaySession { start, end }))
    }

    /// Record (or clear) the folder state a restore or switch left (see [`Settled`]).
    pub fn mark_settled(&self, game_key: &str, settled: Option<Settled>) -> Result<()> {
        self.update_state(game_key, |s| s.settled = settled)
    }

    pub fn create_slot(&self, game_key: &str, name: &str) -> Result<Slot> {
        let name = clean_name(name)?;
        let _g = self.locked();
        let mut state = self.state_of(game_key)?;
        free_name(&state, &name, None)?;
        let slot = Slot { id: uuid::Uuid::new_v4().simple().to_string()[..12].to_string(), name, created: Utc::now() };
        state.slots.push(slot.clone());
        self.store_slots(game_key, &state)?;
        Ok(slot)
    }

    pub fn rename_slot(&self, game_key: &str, id: &str, name: &str) -> Result<()> {
        let name = clean_name(name)?;
        let _g = self.locked();
        let mut state = self.state_of(game_key)?;
        free_name(&state, &name, Some(id))?;
        let slot = state.slots.iter_mut().find(|s| s.id == id).ok_or_else(|| Error::msg("That save no longer exists."))?;
        slot.name = name;
        self.store_slots(game_key, &state)
    }

    /// Delete a save and all of its backups. The active save can't be deleted.
    pub fn delete_slot(&self, game_key: &str, id: &str) -> Result<()> {
        let _g = self.locked();
        let mut state = self.state_of(game_key)?;
        if state.active == id {
            return Err(Error::msg("This is the save you're playing now. Switch to another save before deleting it."));
        }
        for e in self.sync()?.entries.into_iter().filter(|e| e.game_key == game_key && e.slot == id) {
            self.remove_entry(&e.id)?;
        }
        state.slots.retain(|s| s.id != id);
        self.store_slots(game_key, &state)?;
        self.gc()?;
        Ok(())
    }

    pub fn set_active(&self, game_key: &str, id: &str) -> Result<()> {
        let _g = self.locked();
        let mut state = self.state_of(game_key)?;
        if !state.slots.iter().any(|s| s.id == id) {
            return Err(Error::msg("That save no longer exists."));
        }
        state.active = id.to_string();
        self.store_slots(game_key, &state)
    }

    /// The newest full backup of each of a game's saves, by save.
    pub fn latest_of_each(&self, game_key: &str) -> Result<HashMap<String, BackupEntry>> {
        let mut out = HashMap::new();
        for e in self.list()?.into_iter().filter(|e| e.game_key == game_key && e.kind != BackupKind::Safety) {
            out.entry(e.slot.clone()).or_insert(e);
        }
        Ok(out)
    }

    /// Newest full backup of a save (safety copies hold only replaced files, so they don't count).
    pub fn latest_in_slot(&self, game_key: &str, id: &str) -> Result<Option<BackupEntry>> {
        Ok(self.list()?.into_iter().find(|e| e.game_key == game_key && e.slot == id && e.kind != BackupKind::Safety))
    }

    /// Move a backup into another save.
    pub fn assign_slot(&self, backup_id: &str, slot: &str) -> Result<BackupEntry> {
        self.edit(backup_id, |e| e.slot = slot.to_string())
    }

    /// The backup's file within this folder.
    pub(crate) fn relative(&self, e: &BackupEntry) -> Option<PathBuf> {
        e.path.strip_prefix(&self.root).ok().map(Path::to_path_buf)
    }

    /// Put a copy of `from`'s backup `entry` here, `file` being its archive. The files it
    /// lists must be here already.
    pub(crate) fn add_copy(&self, from: &Vault, entry: &BackupEntry, mut file: std::fs::File) -> Result<()> {
        let rel = from.relative(entry).ok_or_else(|| Error::msg("That backup is in another folder."))?;
        let dest = self.root.join(rel);
        std::fs::create_dir_all(dest.parent().unwrap_or(&self.root))?;
        let tmp = dest.with_extension("checkpoint.partial");
        let mut out = std::fs::File::create(&tmp)?;
        std::io::copy(&mut file, &mut out)?;
        out.sync_all()?;
        drop(out);
        let _g = self.locked();
        crate::files::replace(&tmp, &dest)?;
        let mut idx = self.load_index()?;
        idx.entries.retain(|e| e.path != dest);
        idx.entries.push(BackupEntry { path: dest, ..entry.clone() });
        idx.entries.sort_by(|a, b| b.created.cmp(&a.created));
        self.save_index(&idx)
    }

    /// Take over labels, kept-forever marks, save names and what is known about the save
    /// being played from `from`, for what both hold.
    /// Backups and saves that are only here stay as they are.
    pub(crate) fn follow(&self, from: &Vault) -> Result<()> {
        let theirs = from.list()?;
        let names = from.all_slots(&theirs);
        let by_file: HashMap<PathBuf, &BackupEntry> = theirs.iter().filter_map(|e| Some((from.relative(e)?, e))).collect();

        let _g = self.locked();
        let mut idx = self.sync()?;
        let mut changed = false;
        for e in &mut idx.entries {
            let Some(t) = self.relative(e).and_then(|p| by_file.get(&p).copied()) else { continue };
            let new = BackupEntry { path: e.path.clone(), ..t.clone() };
            if *e != new {
                *e = new;
                changed = true;
            }
        }
        if changed {
            self.save_index(&idx)?;
        }

        let mut file = self.load_slots()?;
        let mut changed = false;
        for (key, state) in names {
            let mine = file.games.entry(key).or_default();
            let before = mine.clone();
            for slot in state.slots {
                match mine.slots.iter_mut().find(|s| s.id == slot.id) {
                    Some(s) => *s = slot,
                    None => mine.slots.push(slot),
                }
            }
            mine.active = Some(state.active);
            mine.cloud_replaced = state.cloud_replaced;
            mine.switched = state.switched;
            mine.review = state.review;
            mine.settled = state.settled;
            mine.last_session = state.last_session;
            changed |= *mine != before;
        }
        if changed {
            write_json(&self.root.join(SLOTS), &file)?;
        }
        Ok(())
    }

    /// Total bytes used by the history: version archives plus stored files.
    pub fn usage(&self) -> Result<u64> {
        let archives: u64 = self.list()?.iter().filter_map(|e| std::fs::metadata(&e.path).ok()).map(|m| m.len()).sum();
        Ok(archives + self.objects().size())
    }
}

/// Two saves with one name can't be told apart. `own`: the save being renamed.
fn free_name(state: &SlotState, name: &str, own: Option<&str>) -> Result<()> {
    let taken = state.slots.iter().any(|s| Some(s.id.as_str()) != own && s.name.to_lowercase() == name.to_lowercase());
    if taken {
        return Err(Error::msg(format!("This game already has a save called {name}. Pick another name.")));
    }
    Ok(())
}

fn clean_name(name: &str) -> Result<String> {
    let n: String = name.trim().chars().take(60).collect();
    if n.is_empty() {
        return Err(Error::msg("Give the save a name."));
    }
    Ok(n)
}

#[cfg(test)]
#[path = "vault_tests.rs"]
mod tests;
