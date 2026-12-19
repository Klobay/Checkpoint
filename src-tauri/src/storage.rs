//! What the history takes on disk, and making it smaller.

use std::sync::Arc;

use checkpoint_core::archive;
use checkpoint_core::library::ActivityKind;
use checkpoint_core::vault::GameStorage;
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

use crate::state::{human_size, AppState};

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
        let _w = st.work.lock().unwrap();
        let freed = st.vault()?.free_up_space(st.settings().retention).map_err(|e| e.to_string())?;
        st.activity(ActivityKind::Backup, "Old backups cleaned up", &format!("{} freed", human_size(freed)), true);
        Ok(freed)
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
            let _w = state.work.lock().unwrap();
            if e.path.is_file() && archive::convert_to_stored(&e.path, &objects).unwrap_or(false) {
                converted += 1;
            }
        }
        if converted == 0 {
            return;
        }
        let _w = state.work.lock().unwrap();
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
