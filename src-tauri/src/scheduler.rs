//! Background work: first scan at startup, then scheduled backups of changed games.

use std::sync::Arc;
use std::time::Duration;

use checkpoint_core::vault::BackupKind;
use tauri::{AppHandle, Emitter};

use crate::state::AppState;

const TICK: Duration = Duration::from_secs(60);
/// First scheduled run shortly after launch, so a fresh session is covered early.
const FIRST_RUN: Duration = Duration::from_secs(120);

pub fn start(app: AppHandle, state: Arc<AppState>) {
    tauri::async_runtime::spawn(async move {
        // Startup: refresh the library (cached results are shown meanwhile).
        let (a, st) = (app.clone(), state.clone());
        let _ = tauri::async_runtime::spawn_blocking(move || st.scan(&a)).await;
        let _ = app.emit("library-updated", ());
        let _ = crate::manifest_update::update(state.clone(), false).await;

        let started = std::time::Instant::now();
        let mut last_run: Option<std::time::Instant> = None;
        loop {
            tokio::time::sleep(TICK).await;
            let Some(hours) = state.settings().schedule_hours else { continue };
            let due = match last_run {
                None => started.elapsed() >= FIRST_RUN,
                Some(t) => t.elapsed() >= Duration::from_secs(hours as u64 * 3600),
            };
            if !due {
                continue;
            }
            last_run = Some(std::time::Instant::now());
            let (a, st) = (app.clone(), state.clone());
            let _ = tauri::async_runtime::spawn_blocking(move || {
                st.scan(&a);
                st.backup_changed(&a, BackupKind::Scheduled)
            })
            .await;
            let _ = app.emit("library-updated", ());
        }
    });
}
