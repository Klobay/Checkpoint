//! What the history takes on disk, and making it smaller.

use std::path::PathBuf;
use std::sync::Arc;

use checkpoint_core::archive;
use checkpoint_core::library::{ActivityKind, Settings};
use checkpoint_core::second_place;
use checkpoint_core::vault::{CheckReport, GameStorage, Vault};
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

use crate::state::{emit_progress, human_size, AppState};

type R<T> = Result<T, String>;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageReport {
    pub total: u64,
    pub games: Vec<GameStorage>,
}

#[tauri::command]
pub async fn storage_report(state: State<'_, Arc<AppState>>) -> R<StorageReport> {
    let st = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let vault = st.vault()?;
        let games = vault.storage().map_err(|e| e.to_string())?;
        let total = vault.usage().map_err(|e| e.to_string())?;
        Ok(StorageReport { total, games })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Convert old versions, thin every game and remove unused files. Returns bytes freed.
#[tauri::command]
pub async fn free_up_space(app: AppHandle, state: State<'_, Arc<AppState>>) -> R<u64> {
    let st = state.inner().clone();
    let r = tauri::async_runtime::spawn_blocking(move || {
        let _w = st.working();
        let freed = st.vault()?.free_up_space(st.settings().retention).map_err(|e| e.to_string())?;
        st.activity(ActivityKind::Backup, "Old backups cleaned up", &format!("{} freed", human_size(freed)), true);
        Ok(freed)
    })
    .await
    .map_err(|e| e.to_string())?;
    let _ = app.emit("library-updated", ());
    r
}

/// Read every backup back; damaged ones are mended from the second place when it has them.
#[tauri::command]
pub async fn check_backups(app: AppHandle, state: State<'_, Arc<AppState>>) -> R<CheckReport> {
    let st = state.inner().clone();
    let a = app.clone();
    let r = tauri::async_runtime::spawn_blocking(move || {
        let second = st.settings().second_dir.and_then(|d| Vault::open(&d).ok());
        let progress = &mut |done: usize, total: usize| emit_progress(&a, "check", done as u64, total.max(1) as u64, "");
        let report = st.vault()?.check(second.as_ref(), progress).map_err(|e| e.to_string())?;
        emit_progress(&a, "check", 1, 1, "");
        let mended = if report.mended > 0 { format!(", {} mended from the second place", report.mended) } else { String::new() };
        let detail = format!("{} checked, {} damaged{mended}", report.checked, report.damaged.len());
        let ok = report.damaged.is_empty();
        st.activity(if ok { ActivityKind::Backup } else { ActivityKind::Error }, "Backups checked", &detail, ok);
        Ok(report)
    })
    .await
    .map_err(|e| e.to_string())?;
    let _ = app.emit("library-updated", ());
    r
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Moved {
    pub settings: Settings,
    pub copied: usize,
    /// Damaged backups, which stay in the old folder only.
    pub failed: usize,
    /// The old folder. Nothing in it is deleted.
    pub old_dir: PathBuf,
}

/// Use another backups folder (`None`: the default one) and bring every backup along. The
/// setting changes once all of them are there, so a drive that fails halfway loses nothing.
#[tauri::command]
pub async fn move_backups(app: AppHandle, state: State<'_, Arc<AppState>>, picked: Option<PathBuf>) -> R<Moved> {
    let st = state.inner().clone();
    let a = app.clone();
    let r = tauri::async_runtime::spawn_blocking(move || {
        let s = |e: checkpoint_core::Error| e.to_string();
        let old = st.vault()?;
        let chosen = picked.map(|p| second_place::folder_in(&p));
        let dir = st.vault_dir_of(&Settings { vault_dir: chosen.clone(), ..st.settings() });
        if second_place::overlap(&old.root, &dir) {
            return Err("Pick a folder outside the one you use now.".into());
        }
        if st.settings().second_dir.is_some_and(|d| second_place::overlap(&dir, &d)) {
            return Err("Pick a folder outside your second place, or stop using the second place first.".into());
        }
        if chosen.is_none() {
            std::fs::create_dir_all(dir.parent().unwrap_or(&dir)).map_err(|e| e.to_string())?;
        }
        let step = &mut |done: usize, total: usize| {
            emit_progress(&a, "move", done as u64, total.max(1) as u64, "");
            true
        };
        let first = second_place::sync(&old, &dir, usize::MAX, step).map_err(s)?;
        // Backups made meanwhile, with new ones held back.
        let _w = st.working();
        let rest = second_place::sync(&old, &dir, usize::MAX, step).map_err(s)?;
        let mut current = st.settings.lock().unwrap();
        let settings = Settings { vault_dir: chosen, ..current.clone() };
        st.store.save_settings(&settings).map_err(s)?;
        *current = settings.clone();
        drop(current);
        emit_progress(&a, "move", 1, 1, "");
        let copied = first.copied + rest.copied;
        st.activity(ActivityKind::Backup, "Backups folder changed", &format!("{copied} backups copied to {}", dir.display()), true);
        Ok(Moved { settings, copied, failed: rest.failed, old_dir: old.root })
    })
    .await
    .map_err(|e| e.to_string())?;
    let _ = app.emit("library-updated", ());
    r
}

/// Histories made by earlier versions hold a full copy of every file in every
/// version. Convert them in the background once the app has started.
pub fn carry_over(app: AppHandle, state: Arc<AppState>) {
    std::thread::spawn(move || {
        let Ok(vault) = state.vault() else { return };
        let Ok(list) = vault.list() else { return };
        let objects = vault.objects();
        let before = vault.usage().unwrap_or(0);
        let mut converted = 0;
        for e in list {
            // One version at a time, so backups and restores don't wait for all of it,
            // and a version deleted meanwhile isn't written back.
            let _w = state.working();
            if e.path.is_file() && archive::convert_to_stored(&e.path, &objects).unwrap_or(false) {
                converted += 1;
            }
        }
        if converted == 0 {
            return;
        }
        let _w = state.working();
        let _ = vault.gc();
        let freed = before.saturating_sub(vault.usage().unwrap_or(before));
        state.activity(
            ActivityKind::Backup,
            "Backups made smaller",
            &format!("{converted} backups now share unchanged files · {} freed", human_size(freed)),
            true,
        );
        drop(_w);
        let _ = app.emit("library-updated", ());
    });
}
