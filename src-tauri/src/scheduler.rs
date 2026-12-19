//! Background work: a check (scan, then back up changed games) at startup, then
//! scheduled checks. Bringing the window back to the front also runs a check
//! (see `lib.rs`); `AppState::check_now` keeps them at least a minute apart.

use std::sync::Arc;
use std::time::{Duration, Instant};

use tauri::AppHandle;

use crate::state::AppState;

const TICK: Duration = Duration::from_secs(60);

pub fn start(app: AppHandle, state: Arc<AppState>) {
    tauri::async_runtime::spawn(async move {
        // Startup: refresh the library (cached results are shown meanwhile) and
        // store any progress made since the app last ran.
        let (a, st) = (app.clone(), state.clone());
        let _ = tauri::async_runtime::spawn_blocking(move || st.check_now(&a)).await;
        // Then the save database, every launch. A new list can find more games: scan again.
        let before = Arc::as_ptr(&state.manifest()) as usize;
        let _ = crate::manifest_update::update(state.clone(), false).await;
        if Arc::as_ptr(&state.manifest()) as usize != before {
            let (a, st) = (app.clone(), state.clone());
            let _ = tauri::async_runtime::spawn_blocking(move || st.scan(&a)).await;
        }

        let mut last_run = Instant::now();
        loop {
            tokio::time::sleep(TICK).await;
            let st = state.clone();
            let _ = tauri::async_runtime::spawn_blocking(move || st.watch_played()).await;
            let Some(hours) = state.settings().schedule_hours else { continue };
            if last_run.elapsed() < Duration::from_secs(hours as u64 * 3600) {
                continue;
            }
            last_run = Instant::now();
            let (a, st) = (app.clone(), state.clone());
            let _ = tauri::async_runtime::spawn_blocking(move || st.check_now(&a)).await;
        }
    });
}

/// The window came back to the front: check for new progress in the background.
pub fn on_focus(app: &AppHandle, state: Arc<AppState>) {
    let a = app.clone();
    tauri::async_runtime::spawn_blocking(move || state.check_now(&a));
}
