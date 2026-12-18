//! App updates from the public releases repository. The signing key's public half is
//! built in by the release workflow (`CHECKPOINT_UPDATER_PUBKEY`); a build without it
//! (e.g. `npm run tauri dev`) says updates aren't set up instead of failing.

use std::sync::{Arc, Mutex};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::state::AppState;

const PUBKEY: Option<&str> = option_env!("CHECKPOINT_UPDATER_PUBKEY");
const NOT_SET_UP: &str =
    "Updates aren't set up in this build of Checkpoint. Install a release build to get updates automatically.";

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub version: String,
    pub notes: Option<String>,
    pub date: Option<String>,
}

#[derive(Default)]
pub struct Pending(pub Mutex<Option<Update>>);

fn info(u: &Update) -> UpdateInfo {
    UpdateInfo { version: u.version.clone(), notes: u.body.clone(), date: u.date.map(|d| d.to_string()) }
}

/// Ask the releases repository for a newer version. Remembers it for `install_update`
/// and tells the window (`update-available`).
pub async fn check(app: &AppHandle) -> Result<Option<UpdateInfo>, String> {
    let Some(key) = PUBKEY.filter(|k| !k.trim().is_empty()) else { return Err(NOT_SET_UP.into()) };
    let updater = app.updater_builder().pubkey(key).build().map_err(|e| e.to_string())?;
    let found = updater.check().await.map_err(|e| {
        format!("Couldn't check for updates. Check your internet connection and try again. Details: {e}")
    })?;
    let out = found.as_ref().map(info);
    *app.state::<Pending>().0.lock().unwrap() = found;
    if let Some(i) = &out {
        let _ = app.emit("update-available", i.clone());
    }
    Ok(out)
}

#[tauri::command]
pub async fn check_update(app: AppHandle) -> Result<Option<UpdateInfo>, String> {
    check(&app).await
}

/// The update found earlier this session, if any.
#[tauri::command]
pub fn pending_update(pending: State<'_, Pending>) -> Option<UpdateInfo> {
    pending.0.lock().unwrap().as_ref().map(info)
}

#[derive(Serialize, Clone)]
struct UpdateProgress {
    done: u64,
    total: Option<u64>,
}

/// Download and install the pending update, then restart into it.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    let update = app.state::<Pending>().0.lock().unwrap().take();
    let update = match update {
        Some(u) => u,
        None => {
            check(&app).await?;
            app.state::<Pending>().0.lock().unwrap().take().ok_or("Checkpoint is already up to date.")?
        }
    };
    let mut done = 0u64;
    let a = app.clone();
    update
        .download_and_install(
            move |chunk, total| {
                done += chunk as u64;
                let _ = a.emit("update-progress", UpdateProgress { done, total });
            },
            || {},
        )
        .await
        .map_err(|e| format!("The update couldn't be installed. Try again, or download it from the releases page. Details: {e}"))?;
    app.restart();
}

/// Check at startup and once a day while the app runs, when the setting is on.
pub fn start(app: AppHandle, state: Arc<AppState>) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(5)).await;
        loop {
            if state.settings().auto_update_check {
                let _ = check(&app).await;
            }
            tokio::time::sleep(std::time::Duration::from_secs(24 * 3600)).await;
        }
    });
}
