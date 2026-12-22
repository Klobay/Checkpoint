//! The Backup page: back up a chosen set of games, plus Checkpoint's own settings.

use std::path::PathBuf;
use std::sync::Arc;

use checkpoint_core::app_backup::{self, AppBackup, AppBackupInfo};
use checkpoint_core::bundle::{self, BundleInfo};
use checkpoint_core::library::ActivityKind;
use checkpoint_core::vault::{BackupEntry, BackupKind};
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

use crate::state::{AppState, LibraryPayload};

type S<'a> = State<'a, Arc<AppState>>;
type R<T> = Result<T, String>;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchFailure {
    pub key: String,
    pub title: String,
    pub error: String,
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct BatchResult {
    pub backed_up: Vec<BackupEntry>,
    pub failed: Vec<BatchFailure>,
    pub settings: Option<AppBackupInfo>,
    pub settings_error: Option<String>,
    /// The backup file written for this batch, when a destination was given.
    pub file: Option<PathBuf>,
    pub file_error: Option<String>,
}

/// Sent before each game so the page can say "Backing up 3 of 9 · Elden Ring".
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct BatchStep {
    index: usize,
    total: usize,
    title: String,
}

impl AppState {
    fn collect_app_backup(&self) -> AppBackup {
        AppBackup {
            format: app_backup::FORMAT,
            created: chrono::Utc::now(),
            machine: self.platform.machine_name(),
            settings: self.settings(),
            custom_games: self.store.load_custom(),
            playtime: self.store.load_playtime(),
            favorites: self.store.load_favorites(),
            pause_games: self.store.load_pause_games(),
        }
    }

    fn restore_app(&self, backup: &AppBackup) -> R<()> {
        let (settings, custom) = app_backup::apply(&self.settings(), &self.store.load_custom(), backup);
        self.store.save_custom(&custom).map_err(|e| e.to_string())?;
        app_backup::restore_extras(&self.store, backup).map_err(|e| e.to_string())?;
        self.store.save_settings(&settings).map_err(|e| e.to_string())?;
        crate::overlay::apply(&settings);
        *self.settings.lock().unwrap() = settings;
        Ok(())
    }

    /// Once a day, if something changed since the newest settings backup. Quietly: a
    /// backups folder that isn't there is already reported by the backups of games.
    pub fn save_app_backup_daily(&self) {
        let Ok(vault) = self.vault() else { return };
        let now = self.collect_app_backup();
        if let Some(newest) = app_backup::list(&vault.root).first() {
            let recent = now.created - newest.created < chrono::Duration::hours(24);
            if recent || app_backup::load(&newest.path).is_ok_and(|b| app_backup::same_content(&b, &now)) {
                return;
            }
        }
        let _ = app_backup::save(&vault.root, &now);
    }

    /// Save Checkpoint's settings and hand-added games into the vault.
    pub fn save_app_backup(&self) -> R<AppBackupInfo> {
        let vault = self.vault()?;
        let backup = self.collect_app_backup();
        let info = app_backup::save(&vault.root, &backup).map_err(|e| e.to_string())?;
        let added = match info.custom_count {
            0 => "settings".to_string(),
            1 => "settings and 1 added game".to_string(),
            n => format!("settings and {n} added games"),
        };
        self.activity(ActivityKind::Backup, "Checkpoint settings backed up", &added, true);
        Ok(info)
    }
}

#[tauri::command]
pub async fn backup_games(
    app: AppHandle,
    state: S<'_>,
    keys: Vec<String>,
    include_settings: bool,
    dest: Option<PathBuf>,
) -> R<BatchResult> {
    let st = state.inner().clone();
    let a = app.clone();
    let r = tauri::async_runtime::spawn_blocking(move || {
        let mut out = BatchResult::default();
        let total = keys.len();
        for (i, key) in keys.iter().enumerate() {
            let title = st.find_scanned(key).map(|g| g.info.title.clone()).unwrap_or_else(|| key.clone());
            let _ = a.emit("backup-batch", BatchStep { index: i + 1, total, title: title.clone() });
            match st.backup_game(&a, key, None, BackupKind::Manual) {
                Ok(e) => out.backed_up.push(e),
                Err(error) => out.failed.push(BatchFailure { key: key.clone(), title, error }),
            }
        }
        if include_settings {
            match st.save_app_backup() {
                Ok(info) => out.settings = Some(info),
                Err(e) => {
                    st.activity(ActivityKind::Error, "Settings backup failed", &e, false);
                    out.settings_error = Some(e);
                }
            }
        }
        if let Some(dest) = dest {
            st.write_backup_file(&dest, &mut out, include_settings);
        }
        out
    })
    .await
    .map_err(|e| e.to_string());
    let _ = app.emit("library-updated", ());
    r
}

impl AppState {
    /// Pack this batch's game backups (and settings) into one `.checkpoint` file at `dest`.
    fn write_backup_file(&self, dest: &std::path::Path, out: &mut BatchResult, include_settings: bool) {
        let archives: Vec<PathBuf> = out.backed_up.iter().map(|e| e.path.clone()).collect();
        if archives.is_empty() && !include_settings {
            out.file_error = Some("No games were backed up, so no backup file was saved.".into());
            return;
        }
        let settings = include_settings.then(|| {
            serde_json::to_vec_pretty(&self.collect_app_backup()).unwrap_or_default()
        });
        match bundle::write_bundle(dest, &self.platform.machine_name(), &archives, settings.as_deref()) {
            Ok(info) => {
                let what = match info.games.len() {
                    1 => "1 game".to_string(),
                    n => format!("{n} games"),
                };
                self.activity(ActivityKind::Backup, "Backup file saved", &format!("{what} · {}", dest.display()), true);
                if let Some(dir) = dest.parent() {
                    let mut s = self.settings();
                    if s.backup_dir.as_deref() != Some(dir) {
                        s.backup_dir = Some(dir.to_path_buf());
                        let _ = self.store.save_settings(&s);
                        *self.settings.lock().unwrap() = s;
                    }
                }
                out.file = Some(dest.to_path_buf());
                // Older Backup page files in the same folder: keep the newest few.
                if let Some(dir) = dest.parent() {
                    bundle::prune_backup_files(dir, KEEP_BACKUP_FILES);
                }
            }
            Err(e) => {
                let msg = e.to_string();
                self.activity(ActivityKind::Error, "Backup file not saved", &msg, false);
                out.file_error = Some(msg);
            }
        }
    }
}

/// Backup page files kept in a folder; older ones named the same way are removed.
const KEEP_BACKUP_FILES: usize = 3;

/// Where the Backup page saves its file by default: the last folder used, else
/// `Documents\Checkpoint\Backups`, with today's date in the name.
#[tauri::command]
pub fn default_backup_file(state: S<'_>) -> PathBuf {
    let dir = state.settings().backup_dir.unwrap_or_else(|| {
        state.platform.base_context().documents.unwrap_or_default().join("Checkpoint").join("Backups")
    });
    let day = chrono::Local::now().format("%Y-%m-%d").to_string();
    let mut path = dir.join(format!("Checkpoint backup {day}.checkpoint"));
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("Checkpoint backup {day} ({n}).checkpoint"));
        n += 1;
    }
    path
}

#[tauri::command]
pub async fn inspect_bundle(path: PathBuf) -> R<Option<BundleInfo>> {
    tauri::async_runtime::spawn_blocking(move || {
        if !bundle::is_bundle(&path) {
            return Ok(None);
        }
        bundle::read_bundle(&path).map(Some).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Copy one game's archive out of a backup file into the temp folder, ready for the
/// restore wizard. Returns its path.
#[tauri::command]
pub async fn extract_bundle_game(path: PathBuf, file: String) -> R<PathBuf> {
    tauri::async_runtime::spawn_blocking(move || {
        let name = file.rsplit('/').next().unwrap_or("game.checkpoint").to_string();
        let dest = std::env::temp_dir().join("Checkpoint").join(uuid_like()).join(name);
        bundle::extract_game(&path, &file, &dest).map_err(|e| e.to_string())?;
        Ok(dest)
    })
    .await
    .map_err(|e| e.to_string())?
}

fn uuid_like() -> String {
    format!("{:x}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0))
}

/// Apply the settings copy stored in a backup file.
#[tauri::command]
pub async fn restore_bundle_settings(app: AppHandle, state: S<'_>, path: PathBuf) -> R<LibraryPayload> {
    let st = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let bytes = bundle::read_settings(&path).map_err(|e| e.to_string())?.ok_or("This backup file has no settings in it.")?;
        let backup: AppBackup = serde_json::from_slice(&bytes).map_err(|_| "The settings in this backup file can't be read.".to_string())?;
        st.restore_app(&backup)?;
        st.activity(ActivityKind::Restore, "Checkpoint settings restored", &format!("From a backup file made on {}", backup.machine), true);
        Ok(st.scan(&app))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn list_app_backups(state: S<'_>) -> R<Vec<AppBackupInfo>> {
    let st = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || Ok(app_backup::list(&st.vault()?.root)))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn restore_app_backup(app: AppHandle, state: S<'_>, path: PathBuf) -> R<LibraryPayload> {
    let st = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let vault = st.vault()?;
        let backup = app_backup::load_from_vault(&vault.root, &path).map_err(|e| e.to_string())?;
        st.restore_app(&backup)?;
        st.activity(
            ActivityKind::Restore,
            "Checkpoint settings restored",
            &format!("From {} · {}", backup.machine, backup.created.format("%Y-%m-%d %H:%M")),
            true,
        );
        Ok(st.scan(&app))
    })
    .await
    .map_err(|e| e.to_string())?
}
