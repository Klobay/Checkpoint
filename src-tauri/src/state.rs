//! Shared app state and the operations commands, the scheduler and the tray use.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};

use checkpoint_core::find::guess;
use checkpoint_core::find::suggestions::{summarize, wanted_for, Reason};
use checkpoint_core::library::{self, ActivityKind, AppStore, CustomGame, GameStatus, GameView, ScannedGame, Settings};
use checkpoint_core::manifest::{Manifest, ManifestIndex};
use checkpoint_core::platform::{self, Platform};
use checkpoint_core::vault::{BackupEntry, BackupKind, BackupRequest, Calm, Vault};
use serde::Serialize;
use crate::saves::archive_game;
use tauri::{AppHandle, Emitter};

/// A game or its launcher can still be writing when a backup starts: try for about 5 seconds.
const CALM: Calm = Calm { tries: 4, pause: std::time::Duration::from_millis(1500) };
/// The size of the backups folder is worked out again after this long.
const SIZE_FOR: std::time::Duration = std::time::Duration::from_secs(600);

/// The size of the backups folder, for the version of its index it was worked out from.
pub struct VaultSize {
    index: std::time::SystemTime,
    at: std::time::Instant,
    bytes: u64,
}

pub struct ManifestData {
    pub manifest: Manifest,
    pub index: ManifestIndex,
    pub source: String,
}

pub struct AppState {
    pub platform: Box<dyn Platform>,
    pub store: AppStore,
    pub manifest: RwLock<Arc<ManifestData>>,
    pub scanned: Mutex<Vec<ScannedGame>>,
    pub scanned_at: Mutex<Option<chrono::DateTime<chrono::Utc>>>,
    pub settings: Mutex<Settings>,
    pub art_cache: PathBuf,
    /// Serializes scans and backups so two never run at once.
    pub work: Mutex<()>,
    /// A `.checkpoint` file the app was launched with (file association).
    pub startup_archive: Mutex<Option<PathBuf>>,
    /// When `check_now` last ran.
    pub last_check: Mutex<Option<std::time::Instant>>,
    /// Games being played now (see `sessions.rs`).
    pub sessions: Mutex<checkpoint_core::sessions::Tracker>,
    /// A game Play started, and when: checked often until it shows up.
    pub play_pending: Mutex<Option<(String, std::time::Instant)>>,
    /// When each running game was last backed up while playing (see `sessions`).
    pub play_backups: Mutex<std::collections::HashMap<String, crate::sessions::PlayBackup>>,
    /// Games that just started, watched for a cloud putting back another save.
    pub cloud_watch: Mutex<std::collections::HashMap<String, crate::sessions::CloudWatch>>,
    pub vault_size: Mutex<Option<VaultSize>>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub op: String,
    pub done: u64,
    pub total: u64,
    pub label: String,
}

pub fn emit_progress(app: &AppHandle, op: &str, done: u64, total: u64, label: &str) {
    let _ = app.emit("progress", Progress { op: op.into(), done, total, label: label.into() });
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryPayload {
    pub games: Vec<GameView>,
    pub scanned_at: Option<chrono::DateTime<chrono::Utc>>,
    pub vault_dir: PathBuf,
    pub vault_bytes: u64,
    pub vault_error: Option<String>,
}

/// The backups folder: the one picked in Settings, or `Documents\Checkpoint\Vault`.
pub fn vault_dir_in(platform: &dyn Platform, data_dir: &Path, settings: &Settings) -> PathBuf {
    settings.vault_dir.clone().unwrap_or_else(|| {
        let documents = platform.base_context().documents;
        documents.unwrap_or_else(|| data_dir.to_path_buf()).join("Checkpoint").join("Vault")
    })
}

impl AppState {
    pub fn new(data_dir: PathBuf) -> AppState {
        let store = AppStore::new(data_dir.clone());
        let settings = store.load_settings();
        let manifest = load_manifest(&data_dir);
        let scanned = store.load_scan_cache();
        AppState {
            platform: platform::current(),
            manifest: RwLock::new(Arc::new(manifest)),
            scanned: Mutex::new(scanned),
            scanned_at: Mutex::new(None),
            settings: Mutex::new(settings),
            art_cache: data_dir.join("art"),
            store,
            work: Mutex::new(()),
            last_check: Mutex::new(None),
            sessions: Mutex::new(Default::default()),
            play_pending: Mutex::new(None),
            play_backups: Mutex::default(),
            cloud_watch: Mutex::new(Default::default()),
            vault_size: Mutex::new(None),
            startup_archive: Mutex::new(crate::args::archive_arg(&crate::args::own())),
        }
    }

    /// Hold this while reading or writing saves and backups. Work that crashed before
    /// doesn't stop later work.
    pub fn working(&self) -> std::sync::MutexGuard<'_, ()> {
        self.work.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn manifest(&self) -> Arc<ManifestData> {
        self.manifest.read().unwrap().clone()
    }

    pub fn settings(&self) -> Settings {
        self.settings.lock().unwrap().clone()
    }

    pub fn vault_dir(&self) -> PathBuf {
        self.vault_dir_of(&self.settings())
    }

    pub fn vault_dir_of(&self, settings: &Settings) -> PathBuf {
        vault_dir_in(self.platform.as_ref(), &self.store.dir, settings)
    }

    pub fn vault(&self) -> Result<Vault, String> {
        let dir = self.vault_dir();
        if let Some(parent) = dir.parent() {
            // Create <Documents>\Checkpoint for the default location.
            if self.settings().vault_dir.is_none() {
                let _ = std::fs::create_dir_all(parent);
            }
        }
        Vault::open(&dir).map_err(|e| e.to_string())
    }

    pub fn activity(&self, kind: ActivityKind, title: &str, detail: &str, ok: bool) {
        let _ = self.store.push_activity(kind, title, detail, ok);
    }

    /// Bytes the backups take. Adding them up reads the whole folder, so it is done again
    /// only when the backups changed.
    fn size_of(&self, vault: &Vault) -> u64 {
        let index = std::fs::metadata(vault.root.join("index.json")).and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
        let known = self.vault_size.lock().unwrap().as_ref().filter(|s| s.index == index && s.at.elapsed() < SIZE_FOR).map(|s| s.bytes);
        known.unwrap_or_else(|| {
            let bytes = vault.usage().unwrap_or(0);
            *self.vault_size.lock().unwrap() = Some(VaultSize { index, at: std::time::Instant::now(), bytes });
            bytes
        })
    }

    pub fn library(&self) -> LibraryPayload {
        let scanned = self.scanned.lock().unwrap().clone();
        let (backups, slots, vault_error, vault_bytes) = match self.vault() {
            Ok(v) => match v.list() {
                Ok(list) => {
                    let bytes = self.size_of(&v);
                    let slots = v.all_slots(&list);
                    (list, slots, None, bytes)
                }
                Err(e) => (vec![], Default::default(), Some(e.to_string()), 0),
            },
            Err(e) => (vec![], Default::default(), Some(e), 0),
        };
        let mut games = library::hide_removed(library::build_views(&scanned, &backups, &slots), &self.store.load_removed());
        let steam = checkpoint_core::detect::steam::steam_root(self.platform.as_ref());
        let sessions = self.sessions.lock().unwrap();
        let guesses = self.store.load_suggestions();
        let playtime = self.store.load_playtime();
        let pause_games = self.store.load_pause_games();
        let favorites: std::collections::HashSet<String> = self.store.load_favorites().into_iter().collect();
        for g in &mut games {
            if g.roots.is_empty() {
                g.suggestions = guesses.for_game(&g.key).into_iter().map(|(p, r)| summarize(&p, r)).collect();
            }
            g.custom_cover = crate::art::custom_cover(&self.art_cache, &g.key).is_some();
            g.custom_banner = crate::art::custom_image(&self.art_cache, &g.key, crate::art::Kind::Banner).is_some();
            g.running = sessions.is_open(&g.key);
            g.playing_since = sessions.started(&g.key);
            g.playtime_secs = playtime.seconds(&g.key);
            g.favorite = favorites.contains(&g.key);
            g.pause = pause_games.get(&g.key).copied();
            g.steam_cloud = match (&steam, g.steam_id) {
                (Some(root), Some(id)) => checkpoint_core::detect::steam::has_cloud(root, &id.to_string()),
                _ => false,
            };
        }
        drop(sessions);
        LibraryPayload {
            games,
            scanned_at: *self.scanned_at.lock().unwrap(),
            vault_dir: self.vault_dir(),
            vault_bytes,
            vault_error,
        }
    }

    pub fn scan(&self, app: &AppHandle) -> LibraryPayload {
        let _w = self.working();
        let m = self.manifest();
        let settings = self.settings();
        let custom = self.store.load_custom();
        let mut stage = 0u64;
        let result = library::scan(self.platform.as_ref(), &m.manifest, &m.index, &settings, &custom, &mut |label| {
            stage += 1;
            emit_progress(app, "scan", stage, 3, label);
        });
        emit_progress(app, "scan", 3, 3, "Done");
        let _ = self.store.save_scan_cache(&result);
        let removed = self.store.load_removed();
        let still = library::refresh_removed(removed.clone(), &result);
        if still.len() != removed.len() {
            let _ = self.store.save_removed(&still);
        }
        let _ = self.store.write_text("scan-report.txt", &library::scan_report(self.platform.as_ref(), &settings, &result));
        self.guess_by_name(&result);
        let count = result.iter().filter(|g| !g.saves.is_empty()).count();
        *self.scanned.lock().unwrap() = result;
        *self.scanned_at.lock().unwrap() = Some(chrono::Utc::now());
        drop(_w);
        let lib = self.library();
        self.activity(
            ActivityKind::Scan,
            "Library scanned",
            &format!("{} games found, {} with saves", lib.games.len(), count),
            true,
        );
        lib
    }

    /// For games with no save folder found: Steam Cloud's unclear folders and folders
    /// named like the game become suggestions.
    fn guess_by_name(&self, games: &[ScannedGame]) {
        let ctx = self.platform.base_context();
        let search = guess::search_folders(&ctx);
        let mut sugg = self.store.load_suggestions();
        for g in games.iter().filter(|g| wanted_for(g)) {
            sugg.offer(&g.info.key, &g.cloud_guesses, Reason::Steam);
            let mut names = vec![g.info.title.clone()];
            names.extend(g.info.install_dir.file_name().map(|n| n.to_string_lossy().into_owned()));
            names.extend(guess::program_names(&g.info.install_dir));
            sugg.offer(&g.info.key, &guess::by_name(&search, &names), Reason::Name);
        }
        let _ = self.store.save_suggestions(&sugg);
    }

    /// A game with no save folder was closed: folders that changed while it ran become
    /// suggestions. True when there is something new to show.
    pub fn guess_after_play(&self, key: &str, start: chrono::DateTime<chrono::Utc>, end: chrono::DateTime<chrono::Utc>) -> bool {
        let Some(game) = self.find_scanned(key) else { return false };
        if !wanted_for(&game) {
            return false;
        }
        let search = guess::search_folders(&self.platform.base_context());
        let changed = guess::changed_during(&search, Some(&game.info.install_dir), start, end);
        let mut sugg = self.store.load_suggestions();
        let news = sugg.offer(key, &changed, Reason::Played);
        news && self.store.save_suggestions(&sugg).is_ok()
    }

    pub fn find_scanned(&self, key: &str) -> Option<ScannedGame> {
        self.scanned.lock().unwrap().iter().find(|g| g.info.key == key).cloned()
    }

    /// Back up one game. `kind` is Manual or Scheduled.
    pub fn backup_game(&self, app: &AppHandle, key: &str, label: Option<String>, kind: BackupKind) -> Result<BackupEntry, String> {
        self.backup_into(app, key, label, kind, None)
    }

    /// Back up the save being played if the folder holds anything new. `None` when it
    /// holds exactly the newest backup (new dates are then remembered, so the game
    /// stops showing as changed) or no files at all.
    pub fn backup_if_new(&self, app: &AppHandle, key: &str, label: Option<String>, kind: BackupKind) -> Result<Option<BackupEntry>, String> {
        let game = self.find_scanned(key).ok_or_else(|| "This game is no longer in the library. Scan again.".to_string())?;
        let vault = self.vault()?;
        {
            let _w = self.working();
            let saves = self.fresh_saves(&game);
            if saves.is_empty() {
                return Ok(None);
            }
            match self.reconcile(&vault, &game, &saves) {
                crate::autocheck::Reconciled::UpToDate => {
                    let _ = checkpoint_core::autosave::settle(&vault, key, &saves);
                    let _ = vault.keep_last_of_session(key);
                    if let Some(g) = self.scanned.lock().unwrap().iter_mut().find(|g| g.info.key == key) {
                        g.saves = saves;
                    }
                    return Ok(None);
                }
                crate::autocheck::Reconciled::Review => return Err(crate::autocheck::review_message(&game.info.title)),
                crate::autocheck::Reconciled::Ready => {}
            }
        }
        self.backup_into(app, key, label, kind, None).map(Some)
    }

    /// Back up one game into `slot` (`None`: the save being played).
    pub fn backup_into(
        &self,
        app: &AppHandle,
        key: &str,
        label: Option<String>,
        kind: BackupKind,
        slot: Option<String>,
    ) -> Result<BackupEntry, String> {
        let game = self.find_scanned(key).ok_or_else(|| "This game is no longer in the library. Scan again.".to_string())?;
        let vault = self.vault()?;
        // Hold the work lock while reading the files too, so a backup never sees a
        // save folder halfway through a switch.
        let _w = self.working();
        // Refresh file list right before backing up so the archive matches the disk.
        let saves = self.fresh_saves(&game);
        let title = game.info.title.clone();
        // Backing up into the save being played: make sure the files belong to it.
        let into_active = slot.is_none();
        if into_active && self.reconcile(&vault, &game, &saves) == crate::autocheck::Reconciled::Review {
            return Err(crate::autocheck::review_message(&title));
        }
        let (entry, saves) = vault
            .backup_calm(
                &|saves| BackupRequest {
                    game: archive_game(&game),
                    saves,
                    label: label.clone(),
                    kind,
                    machine: self.platform.machine_name(),
                    store: game.info.store.as_str().into(),
                    registry: self.export_registry(&saves.registry_keys),
                    slot: slot.clone(),
                    while_playing: false,
                },
                &|| self.fresh_saves(&game),
                CALM,
                &mut |done, total| emit_progress(app, "backup", done, total.max(1), &title),
            )
            .map_err(|e| {
                self.activity(ActivityKind::Error, &format!("Backup of {title} failed"), &e.to_string(), false);
                e.to_string()
            })?;
        if into_active {
            // The switch's files are now stored as progress in the save being played.
            let _ = vault.clear_switch(key);
        }
        self.thin(&vault, key, &title);
        // Keep the cached scan in step with what was archived.
        if let Some(g) = self.scanned.lock().unwrap().iter_mut().find(|g| g.info.key == key) {
            g.saves = saves;
        }
        self.activity(
            ActivityKind::Backup,
            &format!("{title} backed up"),
            &format!("{} files · {}", entry.file_count, human_size(entry.size)),
            true,
        );
        Ok(entry)
    }

    pub fn fresh_saves(&self, game: &ScannedGame) -> checkpoint_core::detect::SaveSet {
        let m = self.manifest();
        let ctx = self.platform.base_context();
        let mut saves = match m.manifest.games.get(&game.info.key) {
            Some(entry) if game.info.store == library::Store::SavesOnly => {
                checkpoint_core::detect::find_saves(entry, &ctx)
            }
            Some(entry) => checkpoint_core::detect::find_saves(
                entry,
                &ctx.for_game(Some(game.info.root.clone()), Some(game.info.install_dir.clone())),
            ),
            None => checkpoint_core::detect::SaveSet::default(),
        };
        saves.registry_keys.retain(|k| self.platform.reg_export(k).is_some());
        let steam = checkpoint_core::detect::steam::steam_root(self.platform.as_ref());
        if let (Some(steam), Some(id), false) = (&steam, game.steam_id, game.info.store == library::Store::SavesOnly) {
            use checkpoint_core::find::steam_cloud::{add_cloud_folders, cloud_folders};
            let gctx = ctx.for_game(Some(game.info.root.clone()), Some(game.info.install_dir.clone()));
            add_cloud_folders(&mut saves, &cloud_folders(steam, id, Some(&game.info.install_dir), &gctx), &gctx);
        }
        if game.custom {
            for c in self.store.load_custom().iter().filter(|c| c.key == game.info.key) {
                let gctx = ctx.for_game(None, c.install_dir.clone());
                for d in &c.save_dirs {
                    if d.is_dir() {
                        saves.add_dir(&checkpoint_core::paths::templatize(d, &gctx), d);
                    }
                }
            }
        }
        saves
    }

    pub fn export_registry(&self, keys: &[String]) -> Option<serde_json::Value> {
        let mut out = serde_json::Map::new();
        for k in keys {
            if let Some(serde_json::Value::Object(v)) = self.platform.reg_export(k) {
                out.extend(v);
            }
        }
        (!out.is_empty()).then_some(serde_json::Value::Object(out))
    }

    /// Back up every game whose saves changed or were never backed up.
    pub fn backup_changed(&self, app: &AppHandle, kind: BackupKind) -> Vec<BackupEntry> {
        let keys: Vec<String> = self
            .library()
            .games
            .into_iter()
            .filter(|g| matches!(g.status, GameStatus::Changed | GameStatus::NeverBackedUp))
            // A running game may be writing its saves; the next check picks them up.
            .filter(|g| self.running_program(g.install_dir.as_deref()).is_none())
            .map(|g| g.key)
            .collect();
        // Games waiting for the user are skipped; same content with new dates is
        // remembered rather than stored again.
        keys.iter().filter_map(|k| self.backup_if_new(app, k, None, kind).ok().flatten()).collect()
    }

    /// Without scheduled backups, still recognise saves put back by a launcher and
    /// flag files that need a look, so the next backup goes to the right save.
    fn reconcile_changed(&self) {
        let keys: Vec<String> = self
            .library()
            .games
            .into_iter()
            .filter(|g| g.status == GameStatus::Changed)
            .filter(|g| self.running_program(g.install_dir.as_deref()).is_none())
            .map(|g| g.key)
            .collect();
        for k in keys {
            self.reconcile_key(&k);
        }
    }

    /// Thin a game's history; a failed check is reported and keeps every version.
    pub fn thin(&self, vault: &checkpoint_core::vault::Vault, key: &str, title: &str) {
        if let Err(e) = vault.apply_retention(key, self.settings().retention) {
            self.activity(ActivityKind::Error, &format!("Old backups of {title} were kept"), &e.to_string(), false);
        }
    }

    /// After files were written into a game's save folder: when they are the newest
    /// backup of the save being played, their new dates don't count as progress.
    pub fn settle(&self, key: &str) {
        let (Some(game), Ok(vault)) = (self.find_scanned(key), self.vault()) else { return };
        let saves = self.fresh_saves(&game);
        let _ = checkpoint_core::autosave::settle(&vault, key, &saves);
        if let Some(g) = self.scanned.lock().unwrap().iter_mut().find(|g| g.info.key == key) {
            g.saves = saves;
        }
    }

    /// Name of the game's program if it is running.
    pub fn running_program(&self, install_dir: Option<&Path>) -> Option<String> {
        install_dir.and_then(|d| checkpoint_core::switch::running_program(self.platform.as_ref(), d))
    }

    /// Refuse to change a game's files while it runs: it would write its own over them.
    pub fn not_while_running(&self, key: &str, then: &str) -> Result<(), String> {
        let Some(g) = self.find_scanned(key) else { return Ok(()) };
        let dir = (!g.info.install_dir.as_os_str().is_empty()).then_some(g.info.install_dir.as_path());
        match self.running_program(dir) {
            Some(exe) => Err(format!("{} is running ({exe}). Close the game, then {then}.", g.info.title)),
            None => Ok(()),
        }
    }

    /// Scan and back up changed games, at most once a minute. Runs when the app
    /// starts, when its window comes back to the front, and on the schedule.
    pub fn check_now(&self, app: &AppHandle) {
        {
            let mut last = self.last_check.lock().unwrap();
            if last.is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(60)) {
                return;
            }
            *last = Some(std::time::Instant::now());
        }
        self.scan(app);
        self.finish_switches(app);
        if self.settings().schedule_hours.is_some() {
            self.backup_changed(app, BackupKind::Scheduled);
        } else {
            self.reconcile_changed();
        }
        self.save_app_backup_daily();
        let _ = app.emit("library-updated", ());
    }

    pub fn save_custom(&self, games: &[CustomGame]) -> Result<(), String> {
        self.store.save_custom(games).map_err(|e| e.to_string())
    }

    /// Path context for restoring `key`: bound to its install when detected.
    pub fn restore_context(&self, key: &str) -> checkpoint_core::paths::PathContext {
        let ctx = self.platform.base_context();
        match self.find_scanned(key) {
            Some(g) if !g.info.install_dir.as_os_str().is_empty() => {
                ctx.for_game(Some(g.info.root.clone()), Some(g.info.install_dir.clone()))
            }
            _ => {
                // Not installed: Steam userdata can still resolve against the Steam root.
                match checkpoint_core::detect::steam::steam_root(self.platform.as_ref()) {
                    Some(root) => ctx.for_game(Some(root), None),
                    None => ctx,
                }
            }
        }
    }

    /// The game's wide image from Steam's library cache on this PC.
    pub fn hero_path(&self, key: &str) -> Option<PathBuf> {
        let id = self.steam_id(key)?;
        let steam = checkpoint_core::detect::steam::steam_root(self.platform.as_ref())?;
        checkpoint_core::detect::steam::find_hero(&steam, &id.to_string())
    }

    pub fn logo_path(&self, key: &str) -> Option<PathBuf> {
        let id = self.steam_id(key)?;
        let steam = checkpoint_core::detect::steam::steam_root(self.platform.as_ref())?;
        checkpoint_core::detect::steam::find_logo(&steam, &id.to_string())
    }

    pub fn art_path(&self, key: &str) -> Option<PathBuf> {
        self.scanned.lock().unwrap().iter().find(|g| g.info.key == key).and_then(|g| g.info.art.clone())
    }

    /// The game's name, for looking up its cover by name.
    pub fn title_for(&self, key: &str) -> Option<String> {
        self.find_scanned(key).map(|g| g.info.title).or_else(|| {
            let known = self.manifest().manifest.games.contains_key(key);
            known.then(|| key.to_string())
        })
    }

    pub fn steam_id(&self, key: &str) -> Option<u32> {
        self.find_scanned(key)
            .and_then(|g| g.steam_id)
            .or_else(|| self.manifest().manifest.games.get(key).and_then(|g| g.steam.first().copied()))
    }
}

/// The bundled save database (Ludusavi manifest, slimmed). Replaced at runtime by
/// a newer copy in the data folder once the weekly update has run.
pub const BUNDLED_MANIFEST: &[u8] = include_bytes!("../resources/manifest.slim.json.gz");

fn load_manifest(data_dir: &Path) -> ManifestData {
    let cached = data_dir.join("manifest.slim.json.gz");
    let (manifest, source) = match Manifest::load_gz(&cached) {
        Ok(m) if !m.games.is_empty() => (m, "updated".to_string()),
        _ => (Manifest::from_gz_bytes(BUNDLED_MANIFEST).unwrap_or_default(), "bundled".to_string()),
    };
    let index = ManifestIndex::new(&manifest);
    ManifestData { manifest, index, source }
}

pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = bytes as f64;
    let mut i = 0;
    while v >= 1024.0 && i < UNITS.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{bytes} B")
    } else {
        format!("{v:.1} {}", UNITS[i])
    }
}
